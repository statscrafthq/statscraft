//! Drawing of the time series dialogs.

use crate::app::{choice, field, target_list, target_one};
use crate::i18n::{t, t_args};
use crate::stats_dialogs_view::small_field;
use crate::timeseries_dialog::{
    ARIMA_APPLY, ARIMA_CONSTANT, ARIMA_FORECAST, ARIMA_LAGS, ARIMA_LOG, ArimaModel, CHART_JOIN,
    CORRELOGRAM_DISPLAY, Correlogram, CreateRow, CreateSeries, DATE_CASES, Dates, ExpSmoothing,
    IFFT, Parameter, SERIES_FUNCTIONS, SMOOTHING_MODELS, SMOOTHING_PARAMETERS, Season, SeriesChart,
    SeriesOptions, TSET_NEWVAR, TSET_PRINT, TimeRange, TimeSeries, date_units,
};
use eframe::egui::{self, ComboBox, TextEdit, Ui};
use statscraft_data::Dataset;

pub fn body(ui: &mut Ui, data: &Dataset, d: &mut TimeSeries, picked: &mut Vec<String>) {
    match d {
        TimeSeries::Correlogram(d) => correlogram(ui, d, picked),
        TimeSeries::Season(d) => season(ui, d, picked),
        TimeSeries::Create(d) => create(ui, d, picked),
        TimeSeries::Options(d) => options(ui, d),
        TimeSeries::Dates(d) => dates(ui, d),
        TimeSeries::Smoothing(d) => smoothing(ui, d, picked),
        TimeSeries::Arima(d) => arima(ui, d, picked),
        TimeSeries::Range(d) => range(ui, data, d),
        TimeSeries::Chart(d) => chart(ui, d, picked),
        TimeSeries::Spectra(d) => crate::forecast_more_dialog_view::spectra(ui, d, picked),
        TimeSeries::Areg(d) => crate::forecast_more_dialog_view::areg(ui, d, picked),
        TimeSeries::TwoSls(d) => crate::forecast_more_dialog_view::two_sls(ui, d, picked),
        TimeSeries::Tsmodel(d) => crate::tsmodel_dialog_view::tsmodel(ui, d, picked),
        TimeSeries::Tsapply(d) => crate::tsmodel_dialog_view::tsapply(ui, d),
    }
}

/// The log and differencing of the correlograms and the charts.
fn transform(
    ui: &mut Ui,
    ln: &mut bool,
    diff: &mut bool,
    diff_order: &mut String,
    sdiff: &mut bool,
    sdiff_order: &mut String,
    period: &mut String,
) {
    egui::CollapsingHeader::new(t("more-ts-transform"))
        .default_open(true)
        .show(ui, |ui| {
            ui.checkbox(ln, t("more-ts-natural-log-before"));
            ui.horizontal(|ui| {
                ui.checkbox(diff, t("more-ts-difference-degree"));
                small_field(ui, *diff, diff_order);
            });
            ui.horizontal(|ui| {
                ui.checkbox(sdiff, t("more-ts-seasonal-difference-degree"));
                small_field(ui, *sdiff, sdiff_order);
                ui.label(t("more-ts-period-lower"));
                small_field(ui, *sdiff, period);
            });
            ui.weak(t("more-ts-empty-period-tset"));
        });
}

/// A label and a small number field on one line.
fn number(ui: &mut Ui, label: &str, on: bool, text: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        small_field(ui, on, text);
    });
}

fn correlogram(ui: &mut Ui, d: &mut Correlogram, picked: &mut Vec<String>) {
    target_list(ui, t("more-ts-series"), &mut d.variables, picked);
    if d.cross {
        ui.weak(t("more-ts-paired"));
    } else {
        ui.horizontal(|ui| {
            ui.label(t("more-ts-show"));
            for (i, label) in CORRELOGRAM_DISPLAY.iter().enumerate() {
                ui.radio_value(&mut d.display, i, t(label));
            }
        });
    }
    ui.add_space(6.0);
    transform(
        ui,
        &mut d.ln,
        &mut d.diff,
        &mut d.diff_order,
        &mut d.sdiff,
        &mut d.sdiff_order,
        &mut d.period,
    );
    egui::CollapsingHeader::new(t("more-options")).show(ui, |ui| {
        number(ui, t("more-ts-most-lags"), true, &mut d.max_lag);
        ui.weak(if d.cross {
            t("more-ts-empty-tset-7")
        } else {
            t("more-ts-empty-tset-16")
        });
        if !d.cross {
            ui.add_enabled_ui(d.display != 1, |ui| {
                ui.label(t("more-ts-se-autocorrelations"));
                ui.radio_value(&mut d.ma_errors, false, t("more-ts-independence"));
                ui.radio_value(&mut d.ma_errors, true, t("more-ts-bartlett-ma"));
            });
        }
    });
}

fn season(ui: &mut Ui, d: &mut Season, picked: &mut Vec<String>) {
    target_list(ui, t("more-ts-series"), &mut d.variables, picked);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(t("more-model"));
        ui.radio_value(&mut d.additive, false, t("more-ts-multiplicative"));
        ui.radio_value(&mut d.additive, true, t("more-ts-additive"));
    });
    ui.label(t("more-ts-ma-even"));
    ui.radio_value(&mut d.equal, false, t("more-ts-ma-plus-one"));
    ui.radio_value(&mut d.equal, true, t("more-ts-ma-equal"));
    number(ui, t("more-ts-period"), true, &mut d.period);
    ui.weak(t("more-ts-empty-tset-period"));
}

fn create(ui: &mut Ui, d: &mut CreateSeries, picked: &mut Vec<String>) {
    ui.strong(t("more-ts-new-series"));
    if d.rows.is_empty() {
        ui.weak(t("more-ts-none-yet"));
    }
    let mut remove = None;
    for (i, row) in d.rows.iter_mut().enumerate() {
        ui.push_id(i, |ui| create_row(ui, row, &mut remove, i));
    }
    if let Some(i) = remove {
        d.rows.remove(i);
    }
    ui.weak(t("more-ts-names-blanks"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ComboBox::new("function", "")
            .selected_text(t(SERIES_FUNCTIONS[d.function].label))
            .show_index(ui, &mut d.function, SERIES_FUNCTIONS.len(), |i| {
                t(SERIES_FUNCTIONS[i].label)
            });
        // IFFT reads the picked series in pairs: a real part, then an imaginary part
        let ifft = d.function == IFFT;
        let ready = !picked.is_empty() && (!ifft || picked.len().is_multiple_of(2));
        if ui
            .add_enabled(ready, egui::Button::new(t("more-ts-add-picked")))
            .clicked()
        {
            let size = if ifft { 2 } else { 1 };
            for sources in picked.chunks(size) {
                d.rows.push(CreateRow::new(d.function, sources.to_vec()));
            }
            picked.clear();
        }
    });
    if d.function == IFFT {
        ui.weak(t("more-ts-pick-pairs"));
    }
}

fn create_row(ui: &mut Ui, row: &mut CreateRow, remove: &mut Option<usize>, i: usize) {
    let f = &SERIES_FUNCTIONS[row.function];
    ui.horizontal(|ui| {
        ui.add(TextEdit::singleline(&mut row.names).desired_width(150.0));
        ui.monospace(format!("= {}({})", f.keyword, row.sources.join(", ")));
        if !f.first.is_empty() {
            ui.label(t(f.first));
            small_field(ui, true, &mut row.first);
        }
        if !f.second.is_empty() {
            ui.label(t(f.second));
            small_field(ui, true, &mut row.second);
        }
        if ui
            .small_button("\u{d7}")
            .on_hover_text(t("data-remove"))
            .clicked()
        {
            *remove = Some(i);
        }
    });
}

fn options(ui: &mut Ui, d: &mut SeriesOptions) {
    ui.weak(t("more-ts-only-changed"));
    ui.checkbox(&mut d.reset, t("more-ts-reset-first"));
    ui.add_space(6.0);
    choice(ui, t("more-ts-new-variables"), &TSET_NEWVAR, &mut d.newvar);
    number(ui, t("more-ts-most-new-vars"), true, &mut d.mxnewvars);
    number(ui, t("more-ts-most-auto-lags"), true, &mut d.mxauto);
    number(ui, t("more-ts-most-cross-lags"), true, &mut d.mxcross);
    number(ui, t("more-ts-period"), true, &mut d.period);
    number(ui, t("more-ts-confidence"), true, &mut d.cin);
    ui.checkbox(&mut d.include, t("more-user-missing-valid"));
    ui.checkbox(&mut d.acfse_ma, t("more-ts-bartlett-se"));
    choice(ui, t("more-output"), &TSET_PRINT, &mut d.print);
}

fn dates(ui: &mut Ui, d: &mut Dates) {
    let before = d.case;
    ui.horizontal(|ui| {
        ui.label(t("more-ts-cases-are"));
        ComboBox::new("cases", "")
            .selected_text(t(DATE_CASES[d.case].0))
            .show_index(ui, &mut d.case, DATE_CASES.len(), |i| t(DATE_CASES[i].0));
    });
    if d.case != before {
        d.starts = Default::default();
    }
    ui.add_space(6.0);
    ui.strong(t("more-ts-first-case"));
    for (i, (keyword, label, _, _)) in DATE_CASES[d.case].1.iter().enumerate() {
        if !label.is_empty() {
            number(ui, t(label), true, &mut d.starts[i]);
        }
        if *keyword == "OBS" {
            number(ui, t("more-ts-obs-per-cycle"), true, &mut d.period);
        }
    }
    ui.weak(t("more-ts-dates-note"));
}

/// What APPLY does, under its checkbox.
const APPLY_NOTE: &str = "more-ts-apply-note";

fn smoothing(ui: &mut Ui, d: &mut ExpSmoothing, picked: &mut Vec<String>) {
    target_list(ui, t("more-ts-series"), &mut d.variables, picked);
    ui.add_space(6.0);
    choice(ui, t("more-model"), &SMOOTHING_MODELS, &mut d.model);
    if d.seasonal() {
        number(ui, t("more-ts-period"), true, &mut d.period);
        ui.weak(t("more-ts-empty-tset-period"));
        field(ui, t("more-ts-initial-factors"), &mut d.factors, 200.0);
        ui.weak(t("more-ts-factors-note"));
    }
    ui.add_space(6.0);
    ui.strong(t("more-ts-smoothing-parameters"));
    let uses = d.uses();
    for (((_, label), p), used) in SMOOTHING_PARAMETERS.iter().zip(&mut d.parameters).zip(uses) {
        if used {
            ui.push_id(label, |ui| parameter(ui, t(label), p));
        }
    }
    ui.weak(t("more-ts-parameters-note"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.initial, t("more-ts-start-level"));
        small_field(ui, d.initial, &mut d.start);
        ui.label(t("more-ts-and-trend"));
        small_field(ui, d.initial, &mut d.trend);
    });
    ui.weak(t("more-ts-off-computed"));
    ui.checkbox(&mut d.apply, t("more-ts-apply-smoothing"));
    ui.weak(t(APPLY_NOTE));
}

/// One smoothing parameter: a value, or a grid from, to and by.
fn parameter(ui: &mut Ui, label: &str, p: &mut Parameter) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.radio_value(&mut p.grid, false, t("more-ts-value"));
        small_field(ui, !p.grid, &mut p.value);
        ui.radio_value(&mut p.grid, true, t("more-ts-grid-from"));
        small_field(ui, p.grid, &mut p.from);
        ui.label(t("more-ts-to"));
        small_field(ui, p.grid, &mut p.to);
        ui.label(t("more-ts-by"));
        small_field(ui, p.grid, &mut p.step);
    });
}

fn arima(ui: &mut Ui, d: &mut ArimaModel, picked: &mut Vec<String>) {
    target_one(ui, t("more-ts-dependent-series"), &mut d.dependent, picked);
    target_list(ui, t("more-ts-regressors"), &mut d.regressors, picked);
    ui.add_space(6.0);
    ui.strong(t("more-model"));
    egui::Grid::new("orders").show(ui, |ui| {
        ui.label("");
        for heading in [
            t("more-ts-autoregressive"),
            t("more-ts-fn-diff"),
            t("more-ts-moving-average"),
        ] {
            ui.label(heading);
        }
        ui.end_row();
        for (label, orders) in [
            (t("more-ts-nonseasonal"), &mut d.orders),
            (t("more-ts-seasonal"), &mut d.seasonal),
        ] {
            ui.label(label);
            for order in orders.iter_mut() {
                small_field(ui, true, order);
            }
            ui.end_row();
        }
    });
    number(ui, t("more-ts-seasonal-period"), true, &mut d.period);
    ui.weak(t("more-ts-empty-tset-period"));
    choice(ui, t("more-ts-constant"), &ARIMA_CONSTANT, &mut d.constant);
    choice(ui, t("more-ts-transform-dependent"), &ARIMA_LOG, &mut d.log);
    egui::CollapsingHeader::new(t("more-ts-lags-to-fit")).show(ui, |ui| {
        for ((_, label), lags) in ARIMA_LAGS.iter().zip(&mut d.lags) {
            field(ui, t(label), lags, 120.0);
        }
        ui.weak(t("more-ts-lags-note"));
    });
    egui::CollapsingHeader::new(t("more-ts-criteria")).show(ui, |ui| {
        number(ui, t("more-most-iterations"), true, &mut d.mxiter);
        number(ui, t("more-ts-marquardt"), true, &mut d.mxlamb);
        number(ui, t("more-ts-stop-ssq"), true, &mut d.ssqpct);
        number(ui, t("more-ts-stop-estimates"), true, &mut d.pareps);
        number(ui, t("more-ts-confidence"), true, &mut d.cinpct);
        ui.weak(t("more-ts-criteria-note"));
    });
    choice(
        ui,
        t("more-ts-fitted-forecasts"),
        &ARIMA_FORECAST,
        &mut d.forecast,
    );
    choice(ui, t("more-ts-apply-arima"), &ARIMA_APPLY, &mut d.apply);
    if d.apply > 0 {
        ui.weak(t(APPLY_NOTE));
    }
}

fn range(ui: &mut Ui, data: &Dataset, d: &mut TimeRange) {
    let units = date_units(data);
    if units.is_empty() {
        d.by_date = false;
    }
    ui.label(if d.predict {
        t("more-ts-forecast-note")
    } else {
        t("more-ts-use-note")
    });
    ui.horizontal(|ui| {
        ui.label(t("more-ts-range-by"));
        ui.radio_value(&mut d.by_date, false, t("more-ts-case-numbers"));
        ui.add_enabled_ui(!units.is_empty(), |ui| {
            ui.radio_value(&mut d.by_date, true, t("more-ts-dates"));
        });
    });
    if units.is_empty() {
        ui.weak(t("more-ts-dates-need"));
    }
    if d.by_date {
        egui::Grid::new("dates").show(ui, |ui| {
            ui.label("");
            for unit in units.iter().take(4) {
                ui.label(unit.name());
            }
            ui.end_row();
            for (label, values) in [
                (t("more-ts-start"), &mut d.start_date),
                (t("more-ts-end"), &mut d.end_date),
            ] {
                ui.label(label);
                for value in values.iter_mut().take(units.len()) {
                    small_field(ui, true, value);
                }
                ui.end_row();
            }
        });
        ui.weak(t_args(
            "more-ts-date-needs",
            &[("unit", units[0].name().into())],
        ));
    } else {
        number(ui, t("more-ts-start-case"), true, &mut d.start);
        number(ui, t("more-ts-end-case"), true, &mut d.end);
    }
    if d.predict {
        ui.weak(t("more-ts-predict-empty"));
        return;
    }
    ui.weak(t("more-ts-use-empty"));
    let open = match d.by_date {
        true => d
            .start_date
            .iter()
            .chain(&d.end_date)
            .all(|t| t.trim().is_empty()),
        false => d.start.trim().is_empty() && d.end.trim().is_empty(),
    };
    if open {
        d.permanent = false;
    }
    ui.add_enabled(
        !open,
        egui::Checkbox::new(&mut d.permanent, t("more-ts-delete-outside")),
    );
}

fn chart(ui: &mut Ui, d: &mut SeriesChart, picked: &mut Vec<String>) {
    target_list(ui, t("more-ts-series"), &mut d.variables, picked);
    target_one(ui, t("more-ts-case-labels"), &mut d.id, picked);
    ui.weak(t("more-ts-case-labels-note"));
    target_one(ui, t("more-ts-mark"), &mut d.mark, picked);
    ui.add_space(6.0);
    transform(
        ui,
        &mut d.ln,
        &mut d.diff,
        &mut d.diff_order,
        &mut d.sdiff,
        &mut d.sdiff_order,
        &mut d.period,
    );
    egui::CollapsingHeader::new(t("more-ts-format"))
        .default_open(true)
        .show(ui, |ui| match d.variables.len() {
            0 => {
                ui.weak(t("more-ts-choices-depend"));
            }
            1 => {
                ui.checkbox(
                    &mut d.fill,
                    if d.casewise {
                        t("more-ts-fill-left")
                    } else {
                        t("more-ts-fill-under")
                    },
                );
                ui.horizontal(|ui| {
                    ui.label(t("more-ts-reference-line"));
                    ui.radio_value(&mut d.reference, 0, t("more-ts-ref-none"));
                    ui.radio_value(&mut d.reference, 1, t("more-ts-at-mean"));
                    ui.radio_value(&mut d.reference, 2, t("more-ts-at"));
                    small_field(ui, d.reference == 2, &mut d.reference_value);
                });
            }
            _ => choice(ui, t("more-ts-several-series"), &CHART_JOIN, &mut d.join),
        });
    ui.checkbox(&mut d.apply, t("more-ts-apply-chart"));
    ui.weak(t(APPLY_NOTE));
}
