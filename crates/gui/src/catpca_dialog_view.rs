//! Drawing of the Categorical Principal Components dialog.

use crate::app::{checkboxes, choice, field, target_list};
use crate::catpca_dialog::{
    BIPLOT, CATPCA_CONFIGURATIONS, CATPCA_LEVELS, CATPCA_OUTFILE, CATPCA_PLOTS, CATPCA_PRINT,
    CATPCA_ROTATIONS, CATPCA_SAVE, Catpca, LOADING, OBJECT, OBLIMIN, PRINT_DESCRIP, PRINT_LOADING,
    PRINT_OBJECT, PRINT_QUANT, PROJCENTR, PROMAX, RESID, TRANS, TRIPLOT, VAF,
};
use crate::i18n::{t, t_args};
use crate::mds_dialog_view::data_path;
use crate::model_dialogs_view::name_checkboxes;
use crate::scaling_dialog_view::{
    PrintListsMut, model_fields, outfile_section, plot_options, print_lists, save_section,
    variable_grid,
};
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};
use std::path::PathBuf;

pub fn catpca(ui: &mut Ui, d: &mut Catpca, picked: &mut Vec<String>, folder: &mut Option<PathBuf>) {
    target_list(
        ui,
        t("more-catpca-analysis-variables"),
        &mut d.variables,
        picked,
    );
    variable_grid(
        ui,
        &d.variables,
        &mut d.settings,
        &[t("more-catpca-scaling-level")],
        |ui, s| {
            let level = &mut s.level;
            ui.horizontal(|ui| {
                ComboBox::from_id_salt((&s.name, "level"))
                    .selected_text(t(CATPCA_LEVELS[level.level].1))
                    .show_index(ui, &mut level.level, CATPCA_LEVELS.len(), |i| {
                        t(CATPCA_LEVELS[i].1)
                    });
                if level.spline() {
                    ui.label(t("more-catpca-degree"));
                    small_field(ui, true, &mut level.degree);
                    ui.label(t("more-catpca-knots"));
                    small_field(ui, true, &mut level.knots);
                }
            });
        },
    );
    ui.weak(t("more-catpca-spline-hint"));
    target_list(
        ui,
        t("more-catpca-labeling-variables"),
        &mut d.labels,
        picked,
    );
    ui.weak(t("more-catpca-labeling-hint"));
    field(
        ui,
        t("more-catpca-supplementary-cases"),
        &mut d.objects,
        160.0,
    );
    ui.weak(t("more-catpca-cases-hint"));
    ui.add_space(6.0);
    let all = d.all_variables();
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        model_fields(
            ui,
            &mut d.dimensions,
            &mut d.normalization,
            &mut d.q,
            &mut d.max_iterations,
            &mut d.convergence,
        );
        choice(
            ui,
            t("more-object-scores"),
            &CATPCA_CONFIGURATIONS,
            &mut d.configuration,
        );
        if d.configuration > 0 {
            data_path(
                ui,
                t("more-catpca-configuration-file"),
                &mut d.configuration_file,
                false,
                folder,
            );
            ui.weak(t("more-catpca-configuration-hint"));
        }
    });
    egui::CollapsingHeader::new(t("more-catpca-rotation")).show(ui, |ui| {
        choice(
            ui,
            t("more-catpca-method"),
            &CATPCA_ROTATIONS,
            &mut d.rotation,
        );
        ui.horizontal(|ui| {
            ui.label("Kappa");
            small_field(ui, d.rotation == PROMAX, &mut d.kappa);
            ui.label("Delta");
            small_field(ui, d.rotation == OBLIMIN, &mut d.delta);
        });
        ui.weak(t("more-catpca-rotation-hint"));
        ui.add_enabled(
            d.rotation > 0,
            egui::Checkbox::new(&mut d.kaiser, t("more-catpca-kaiser")),
        );
    });
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        checkboxes(ui, &CATPCA_PRINT, &mut d.print);
        if d.print[PRINT_LOADING] {
            ui.checkbox(&mut d.sort_loadings, t("more-catpca-sort-loadings"));
        }
        print_lists(
            ui,
            [
                d.print[PRINT_DESCRIP],
                d.print[PRINT_QUANT],
                d.print[PRINT_OBJECT],
            ],
            (&all, &d.variables),
            PrintListsMut {
                descrip: &mut d.descrip,
                quant: &mut d.quant,
                shown: &mut d.object_shown,
                label: &mut d.object_label,
            },
        );
    });
    egui::CollapsingHeader::new(t("more-plots")).show(ui, |ui| plots(ui, d, &all));
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        save_section(ui, &CATPCA_SAVE, &mut d.save, &mut d.save_roots);
        ui.weak(t("more-catpca-root-hint"));
    });
    egui::CollapsingHeader::new(t("more-catpca-write-files")).show(ui, |ui| {
        outfile_section(
            ui,
            &CATPCA_OUTFILE,
            &mut d.outfile,
            (&mut d.outfile_files, &mut d.outfile_datasets),
            folder,
        );
    });
}

fn plots(ui: &mut Ui, d: &mut Catpca, all: &[String]) {
    let joint = d.joint_plots_allowed();
    egui::Grid::new("catpca plots")
        .num_columns(2)
        .show(ui, |ui| {
            for (i, (_, label)) in CATPCA_PLOTS.iter().enumerate() {
                // shown off where the syntax leaves it out
                let on = joint || (i != BIPLOT && i != TRIPLOT);
                let mut off = false;
                let flag = if on { &mut d.plots[i] } else { &mut off };
                ui.add_enabled(on, egui::Checkbox::new(flag, t(*label)))
                    .on_disabled_hover_text(t("more-catpca-not-independent"));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    let multiple = d.by_level(true);
    for (i, (_, label)) in CATPCA_PLOTS.iter().enumerate() {
        let off = !joint && (i == BIPLOT || i == TRIPLOT);
        if !d.plots[i] || off || i == VAF {
            continue;
        }
        if i == BIPLOT {
            ui.checkbox(&mut d.biplot_centroids, t("more-catpca-biplot-centroids"));
        }
        if i == PROJCENTR {
            ui.horizontal(|ui| {
                ui.label(t("more-catpca-project-centroids"));
                ComboBox::from_id_salt("projected")
                    .selected_text(match d.variables.contains(&d.projected) {
                        true => d.projected.as_str(),
                        false => t("more-catpca-choose"),
                    })
                    .show_ui(ui, |ui| {
                        for name in &d.variables {
                            ui.selectable_value(&mut d.projected, name.clone(), name);
                        }
                    });
            });
        }
        match i {
            OBJECT => ui.label(t("more-catpca-object-labels")),
            LOADING => ui.label(t("more-catpca-loadings-of")),
            PROJCENTR => ui.label(t("more-catpca-onto")),
            _ => ui.label(t_args("more-catpca-plot-of", &[("plot", t(*label).into())])),
        };
        let options = d.plot_options(i);
        ui.push_id(("plot", i), |ui| {
            name_checkboxes(ui, &options, &mut d.plot_variables[i])
        });
        match i {
            LOADING => {
                ui.checkbox(&mut d.loading_centroids, t("more-catpca-loading-centroids"));
                if d.loading_centroids {
                    ui.push_id("centroids", |ui| {
                        name_checkboxes(ui, &multiple, &mut d.centroids)
                    });
                }
            }
            BIPLOT => {
                ui.label(t("more-catpca-biplot-labels"));
                ui.push_id("biplot labels", |ui| {
                    name_checkboxes(ui, all, &mut d.biplot_labels)
                });
            }
            TRIPLOT => {
                ui.label(t("more-catpca-triplot-labels"));
                ui.push_id("triplot labels", |ui| {
                    name_checkboxes(ui, all, &mut d.triplot_labels)
                });
            }
            _ => {}
        }
    }
    ui.weak(t("more-catpca-none-checked"));
    plot_options(
        ui,
        (d.plots[TRANS] || d.plots[RESID], &mut d.plot_dimensions),
        &mut d.label_length,
        &mut d.ndim,
        &mut d.ndim_first,
        &mut d.ndim_last,
    );
    ui.weak(t("more-catpca-dimensions-hint"));
}
