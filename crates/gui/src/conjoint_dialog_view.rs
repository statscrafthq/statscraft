//! Drawing of the conjoint dialogs.

use crate::app::{choice, field, file_dialog, target_list};
use crate::conjoint_dialog::{
    CARD_FORMATS, CONJOINT_DIRECTIONS, CONJOINT_MODELS, CONJOINT_PLOTS, CONJOINT_PRINTS,
    CONJOINT_RECORDS, ConjointAnalysis, Design, FactorModel, Level, OrthogonalPlan, PLAN_OUTPUTS,
    PlanCards, PlanFactor,
};
use crate::i18n::{t, t_args};
use eframe::egui::{self, TextEdit, Ui};
use statscraft_data::Dataset;
use std::path::{Path, PathBuf};

pub fn body(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut Design,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    match d {
        Design::Generate(d) => generate(ui, d, folder),
        Design::Display(d) => display(ui, d, picked, folder),
        Design::Analysis(d) => analysis(ui, data, d, picked, folder),
    }
}

/// A path with Browse: a data file to write or to read, or a text file to write.
fn path_row(
    ui: &mut Ui,
    label: &str,
    path: &mut String,
    save: bool,
    filter: (&'static str, &str),
    folder: &mut Option<PathBuf>,
) {
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.label(label);
        }
        ui.add(TextEdit::singleline(path).desired_width(240.0));
        if ui
            .push_id(label, |ui| ui.button(t("more-browse")))
            .inner
            .clicked()
        {
            let dialog = file_dialog(folder).add_filter(t(filter.0), &[filter.1]);
            let chosen = match save {
                true => dialog.save_file(),
                false => dialog.pick_file(),
            };
            if let Some(mut chosen) = chosen {
                if save && chosen.extension().is_none() {
                    chosen.set_extension(filter.1);
                }
                *folder = chosen.parent().map(Path::to_path_buf);
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
}

const DATA_FILE: (&str, &str) = ("filter-data-file", "sav");

/// An active-data or a data-file choice, with the file's path after the second.
fn source_row(
    ui: &mut Ui,
    title: &str,
    from_file: &mut bool,
    path: &mut String,
    folder: &mut Option<PathBuf>,
) {
    ui.strong(title);
    ui.radio_value(from_file, false, t("more-conj-active-data"));
    ui.horizontal(|ui| {
        ui.radio_value(from_file, true, t("more-conj-a-data-file"));
        if *from_file {
            path_row(ui, "", path, false, DATA_FILE, folder);
        }
    });
}

fn generate(ui: &mut Ui, d: &mut OrthogonalPlan, folder: &mut Option<PathBuf>) {
    let count = d.factors.len();
    d.at = d.at.min(count - 1);
    ui.horizontal(|ui| {
        ui.strong(t_args(
            "more-conj-factor-of",
            &[("n", (d.at + 1).into()), ("count", count.into())],
        ));
        if ui
            .add_enabled(d.at > 0, egui::Button::new(t("more-conj-previous")).small())
            .clicked()
        {
            d.at -= 1;
        }
        if ui
            .add_enabled(
                d.at + 1 < count,
                egui::Button::new(t("more-conj-next")).small(),
            )
            .clicked()
        {
            d.at += 1;
        }
        if ui
            .add(egui::Button::new(t("more-conj-new-factor")).small())
            .clicked()
        {
            d.factors.push(PlanFactor::default());
            d.at = d.factors.len() - 1;
        }
        if ui
            .add_enabled(
                count > 1,
                egui::Button::new(t("more-conj-remove-factor")).small(),
            )
            .clicked()
        {
            d.factors.remove(d.at);
            d.at = d.at.saturating_sub(1);
        }
    });
    let f = &mut d.factors[d.at];
    field(ui, t("more-conj-name"), &mut f.name, 140.0);
    field(ui, t("more-conj-label"), &mut f.label, 200.0);
    ui.label(t("more-conj-levels-hint"));
    let mut remove = None;
    let can_remove = f.levels.len() > 2;
    egui::Grid::new("plan_levels").show(ui, |ui| {
        ui.weak(t("more-conj-value"));
        ui.weak(t("more-conj-label"));
        ui.end_row();
        for (i, level) in f.levels.iter_mut().enumerate() {
            ui.add(TextEdit::singleline(&mut level.value).desired_width(60.0));
            ui.add(TextEdit::singleline(&mut level.label).desired_width(160.0));
            if ui
                .add_enabled(can_remove, egui::Button::new("\u{d7}").small())
                .on_hover_text(t("more-conj-remove-level"))
                .clicked()
            {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        f.levels.remove(i);
    }
    if ui
        .add_enabled(
            f.levels.len() < 9,
            egui::Button::new(t("more-conj-add-level")).small(),
        )
        .clicked()
    {
        // the next whole number after the largest value
        let next = f
            .levels
            .iter()
            .filter_map(|l| l.value.trim().parse::<f64>().ok())
            .fold(0.0, f64::max)
            + 1.0;
        f.levels.push(Level {
            value: format!("{next}"),
            label: String::new(),
        });
    }
    ui.add_space(8.0);
    ui.strong(t("more-conj-plan"));
    field(ui, t("more-conj-fewest-profiles"), &mut d.minimum, 50.0);
    ui.weak(t("more-conj-fewest-hint"));
    field(ui, t("more-conj-holdout-profiles"), &mut d.holdout, 50.0);
    ui.add_enabled(
        !d.holdout.trim().is_empty(),
        egui::Checkbox::new(&mut d.mixed, t("more-conj-mix-holdouts")),
    );
    field(ui, t("more-conj-random-seed"), &mut d.seed, 90.0);
    ui.weak(t("more-conj-seed-hint"));
    ui.add_space(8.0);
    ui.strong(t("more-conj-put-plan"));
    for (i, label) in PLAN_OUTPUTS.iter().enumerate() {
        ui.radio_value(&mut d.output, i, t(label));
    }
    if d.output == 1 {
        path_row(
            ui,
            t("more-conj-file"),
            &mut d.file,
            true,
            DATA_FILE,
            folder,
        );
    }
}

fn display(ui: &mut Ui, d: &mut PlanCards, picked: &mut Vec<String>, folder: &mut Option<PathBuf>) {
    ui.label(t("more-conj-display-hint"));
    target_list(ui, t("more-conj-display-factors"), &mut d.factors, picked);
    ui.add_space(6.0);
    choice(ui, t("more-conj-format"), &CARD_FORMATS, &mut d.format);
    ui.add_space(6.0);
    ui.strong(t("more-conj-title-lines"));
    ui.add(
        TextEdit::multiline(&mut d.title)
            .desired_rows(2)
            .desired_width(300.0),
    );
    ui.strong(t("more-conj-footer-lines"));
    ui.add(
        TextEdit::multiline(&mut d.footer)
            .desired_rows(2)
            .desired_width(300.0),
    );
    ui.weak(t("more-conj-card-hint"));
    if d.format > 0 {
        ui.add_space(6.0);
        ui.label(t("more-conj-cards-file"));
        path_row(
            ui,
            "",
            &mut d.file,
            true,
            ("more-conj-text-file", "txt"),
            folder,
        );
    }
}

fn analysis(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut ConjointAnalysis,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    source_row(
        ui,
        t("more-conj-plan"),
        &mut d.plan_from_file,
        &mut d.plan_file,
        folder,
    );
    d.read_plan();
    ui.add_space(6.0);
    source_row(
        ui,
        t("more-conj-responses-in"),
        &mut d.data_from_file,
        &mut d.data_file,
        folder,
    );
    ui.add_space(6.0);
    ui.strong(t("more-conj-how-recorded"));
    for (i, (_, label)) in CONJOINT_RECORDS.iter().enumerate() {
        ui.radio_value(&mut d.record, i, t(label));
    }
    typed_names(
        ui,
        t("more-conj-response-variables"),
        &mut d.responses,
        picked,
        true,
    );
    ui.weak(t("more-conj-responses-hint"));
    typed_names(ui, t("more-conj-subject"), &mut d.subject, picked, false);
    ui.weak(t("more-conj-subject-hint"));
    ui.add_space(6.0);
    ui.strong(t("more-factors"));
    ui.weak(t("more-conj-left-out-discrete"));
    let levels = d.plan_levels(data).unwrap_or_default();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !levels.is_empty(),
                egui::Button::new(t("more-conj-add-plan-factors")).small(),
            )
            .clicked()
        {
            for (name, _) in &levels {
                if !d.factors.iter().any(|f| f.name.eq_ignore_ascii_case(name)) {
                    d.factors.push(FactorModel {
                        name: name.clone(),
                        ..Default::default()
                    });
                }
            }
        }
        if ui
            .add(egui::Button::new(t("more-conj-new-factor")).small())
            .clicked()
        {
            d.factors.push(FactorModel::default());
        }
    });
    let mut remove = None;
    for (i, f) in d.factors.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut f.name).desired_width(90.0));
                choice(ui, "", &CONJOINT_MODELS, &mut f.model);
                ui.add_enabled_ui(f.model < 2, |ui| {
                    choice(ui, " ", &CONJOINT_DIRECTIONS, &mut f.direction);
                });
                if ui
                    .add(egui::Button::new("\u{d7}").small())
                    .on_hover_text(t("more-conj-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        d.factors.remove(i);
    }
    ui.add_space(8.0);
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        choice(ui, t("more-conj-print"), &CONJOINT_PRINTS, &mut d.print);
        ui.checkbox(&mut d.summary_only, t("more-conj-summary-only"));
        choice(ui, t("more-nn-charts"), &CONJOINT_PLOTS, &mut d.plot);
        ui.label(t("more-conj-utilities"));
        path_row(ui, "", &mut d.utility, true, DATA_FILE, folder);
    });
}

/// Names typed in a field, with Add to put the picked variables in: after what is there
/// (`many`) or in its place.
fn typed_names(ui: &mut Ui, title: &str, text: &mut String, picked: &mut Vec<String>, many: bool) {
    ui.push_id(title, |ui| {
        ui.horizontal(|ui| {
            ui.strong(title);
            if ui
                .add_enabled(
                    !picked.is_empty(),
                    egui::Button::new(t("more-conj-add-picked")).small(),
                )
                .clicked()
            {
                let names: Vec<String> = if many {
                    std::mem::take(picked)
                } else {
                    vec![picked.remove(0)]
                };
                if many && !text.trim().is_empty() {
                    text.push(' ');
                } else {
                    text.clear();
                }
                text.push_str(&names.join(" "));
            }
        });
        ui.add(TextEdit::singleline(text).desired_width(300.0));
    });
}
