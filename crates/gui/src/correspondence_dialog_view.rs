//! Drawing of the Correspondence Analysis dialog.

use crate::app::{checkboxes, choice, field, target_one};
use crate::correspondence_dialog::{
    CA_DISTANCES, CA_NORMALIZATIONS, CA_PLOTS, CA_PRINT, Correspondence, Role, TableVariable,
};
use crate::dialogs::labelled_range;
use crate::i18n::{t, t_args};
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, ScrollArea, TextEdit, Ui};
use statscraft_data::{Dataset, Value};

pub fn correspondence(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut Correspondence,
    picked: &mut Vec<String>,
) {
    table_variable(ui, data, t("more-corr-row-variable"), &mut d.row, picked);
    table_variable(ui, data, t("more-corr-column-variable"), &mut d.column, picked);
    ui.add_space(6.0);
    for (title, v) in [
        (t("more-corr-row-categories"), &mut d.row),
        (t("more-corr-column-categories"), &mut d.column),
    ] {
        egui::CollapsingHeader::new(title).show(ui, |ui| categories(ui, data, title, v));
    }
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        field(ui, t("more-corr-dimensions"), &mut d.dimensions, 40.0);
        choice(ui, t("more-corr-distance"), &CA_DISTANCES, &mut d.distance);
        ui.horizontal(|ui| {
            choice(
                ui,
                t("more-corr-normalization"),
                &CA_NORMALIZATIONS,
                &mut d.normalization,
            );
            let custom = d.normalization == CA_NORMALIZATIONS.len() - 1;
            small_field(ui, custom, &mut d.q);
        });
        ui.weak(t("more-corr-custom-hint"));
    });
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        checkboxes(ui, &CA_PRINT, &mut d.print);
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.permutation, t("more-corr-permuted"));
            small_field(ui, d.permutation, &mut d.permutation_dims);
        });
    });
    egui::CollapsingHeader::new(t("more-plots")).show(ui, |ui| {
        let biplot = d.biplot_allowed();
        egui::Grid::new("ca plots").num_columns(2).show(ui, |ui| {
            for (i, (_, label)) in CA_PLOTS.iter().enumerate() {
                // shown off where the syntax leaves it out
                let on = i > 0 || biplot;
                let mut off = false;
                let flag = if on { &mut d.plots[i] } else { &mut off };
                ui.add_enabled(on, egui::Checkbox::new(flag, t(*label)))
                    .on_disabled_hover_text(t("more-corr-not-principal"));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        field(
            ui,
            t("more-corr-longest-label"),
            &mut d.label_length,
            40.0,
        );
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.ndim, t("more-corr-only-dimensions"));
            small_field(ui, d.ndim, &mut d.ndim_first);
            ui.label(t("more-corr-to"));
            small_field(ui, d.ndim, &mut d.ndim_last);
        });
        ui.weak(t("more-corr-last-hint"));
    });
}

/// The variable with its range; a new variable starts from its lowest and highest labelled
/// value that is not user-missing, and with every category active. Leaving a changed range
/// field forgets the roles of the categories outside the range.
pub(crate) fn table_variable(
    ui: &mut Ui,
    data: &Dataset,
    title: &str,
    v: &mut TableVariable,
    picked: &mut Vec<String>,
) {
    let before = v.name.clone();
    target_one(ui, title, &mut v.name, picked);
    if v.name != before {
        v.roles.clear();
        (v.min, v.max) = labelled_range(data, v.name.trim());
    }
    // roles are forgotten once a field is left (or Enter pressed), not at each digit typed
    let left = ui.push_id(title, |ui| {
        ui.horizontal(|ui| {
            ui.label(t("more-corr-range-from"));
            let min = ui.add(TextEdit::singleline(&mut v.min).desired_width(50.0));
            ui.label(t("more-corr-to"));
            let max = ui.add(TextEdit::singleline(&mut v.max).desired_width(50.0));
            min.lost_focus() || max.lost_focus()
        })
        .inner
    });
    if left.inner {
        v.keep_roles_in_range();
    }
}

/// Each category of the range with its label and its role.
fn categories(ui: &mut Ui, data: &Dataset, id: &str, v: &mut TableVariable) {
    let Ok((min, max)) = v.range() else {
        ui.weak(match v.name.trim().is_empty() {
            true => t("more-corr-choose-first"),
            false => t("more-corr-give-range"),
        });
        return;
    };
    let labels = data
        .variable(&v.name)
        .map(|var| var.value_labels())
        .unwrap_or(&[]);
    let label = |value: i64| {
        labels
            .iter()
            .find(|(l, _)| *l == Value::Number(value as f64))
            .map_or("", |(_, text)| text.as_str())
    };
    let values: Vec<i64> = (min..=max).collect();
    // one group more than are in use, to start a new one
    let groups = v
        .roles
        .iter()
        .filter(|(value, _)| (min..=max).contains(*value))
        .filter_map(|(_, r)| match r {
            Role::Equal(g) => Some(*g),
            Role::Supplementary => None,
        })
        .max()
        .unwrap_or(0)
        + 1;
    let text = |role: Option<Role>| match role {
        None => t("more-corr-active").to_string(),
        Some(Role::Supplementary) => t("more-corr-supplementary").to_string(),
        Some(Role::Equal(g)) => t_args("more-corr-equal-group", &[("group", g.into())]),
    };
    let height = ui.spacing().interact_size.y;
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(220.0)
        .show_rows(ui, height, values.len(), |ui, rows| {
            for &value in &values[rows] {
                ui.horizontal(|ui| {
                    let current = v.roles.get(&value).copied();
                    let mut chosen = current;
                    ComboBox::from_id_salt((id, value))
                        .width(130.0)
                        .selected_text(text(current))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut chosen, None, text(None));
                            for role in std::iter::once(Role::Supplementary)
                                .chain((1..=groups).map(Role::Equal))
                            {
                                ui.selectable_value(&mut chosen, Some(role), text(Some(role)));
                            }
                        });
                    match label(value) {
                        "" => ui.label(value.to_string()),
                        l => ui.label(format!("{value}  {l}")),
                    };
                    if chosen != current {
                        match chosen {
                            Some(role) => v.roles.insert(value, role),
                            None => v.roles.remove(&value),
                        };
                    }
                });
            }
        });
}
