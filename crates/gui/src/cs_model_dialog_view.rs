//! Drawing of the complex samples General Linear Model and Logistic Regression dialogs.

use crate::advanced_dialogs::{forget_old_covariates, forget_old_factors};
use crate::advanced_dialogs_view::{means_editor, plan_path, terms_editor, tests_editor};
use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::cs_model_dialog::{
    COX_BASELINES, COX_INTERVALS, COX_PLOTS, COX_PRINT, COX_SAVE, COX_TIES, CS_ADJUSTMENTS,
    CS_CONTRASTS, CS_INTERCEPTS, CS_LEVELS, CS_PRINT, CS_STATISTICS, CS_TESTS, CsCox, GLM_SAVE,
    Held, LOGISTIC_SAVE, ORDINAL_LINKS, ORDINAL_PARALLEL, ORDINAL_SAVE, OddsRatio, SampleModel,
};
use crate::genlin_dialog::GENLIN_MODELS;
use crate::i18n::{t, t_args};
use crate::stats_dialogs_view::small_field;
use crate::survival_dialog_view::{event_fields, save_fields};
use eframe::egui::{self, ComboBox, TextEdit, Ui};
use std::path::PathBuf;

pub fn sample_model(
    ui: &mut Ui,
    d: &mut SampleModel,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    plan_path(ui, &mut d.plan, false, folder);
    if let Some(c) = &mut d.cox {
        target_one(ui, t("models-cs-start-time"), &mut c.start, picked);
        target_one(ui, t("models-cs-end-time"), &mut d.dependent, picked);
        target_one(ui, t("models-status"), &mut c.status, picked);
        event_fields(
            ui,
            &mut c.event_range,
            &mut c.event_values,
            &mut c.event_from,
            &mut c.event_to,
        );
        ui.weak(t("models-surv-list-values"));
        target_one(ui, t("models-cs-baseline-strata"), &mut c.strata, picked);
    } else {
        target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
    }
    if let Some(o) = &mut d.ordinal {
        ui.checkbox(&mut o.descending, t("models-cs-order-descending"));
    } else if d.logistic {
        ui.horizontal(|ui| {
            ui.label(t("models-reference-category"));
            for (i, label) in CS_LEVELS.iter().enumerate() {
                ui.radio_value(&mut d.reference, i, t(label));
            }
            small_field(ui, d.reference == 2, &mut d.reference_value);
        });
    }
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    forget_old_factors(&d.factors, &mut d.means);
    target_list(ui, t("models-covariates"), &mut d.covariates, picked);
    forget_old_covariates(&d.covariates, &mut d.means_at);
    d.forget_old_odds();
    ui.add_space(6.0);
    let model = d.model_variables();
    let ordinal = d.ordinal.is_some();
    let cox = d.cox.is_some();
    egui::CollapsingHeader::new(t("models-model")).show(ui, |ui| {
        if let Some(o) = &mut d.ordinal {
            choice(
                ui,
                t("models-cs-link-function"),
                &ORDINAL_LINKS,
                &mut o.link,
            );
        }
        ui.add_enabled_ui(d.intercept != 2 || ordinal, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in GENLIN_MODELS.iter().enumerate() {
                    ui.radio_value(&mut d.model, i, t(label));
                }
            });
            ui.add_enabled_ui(d.model == 2, |ui| {
                terms_editor(ui, "model", &model, &mut d.terms);
            });
        });
        // the thresholds of an ordinal model take the intercept's place, and the baseline
        // hazard of a survival model does
        if !ordinal && !cox {
            choice(
                ui,
                t("models-cs-intercept"),
                &CS_INTERCEPTS,
                &mut d.intercept,
            );
            ui.add_enabled_ui(d.intercept == 0, |ui| {
                ui.checkbox(&mut d.show_intercept, t("models-cs-show-intercept"));
            });
        }
    });
    let (statistics, tables) = d.offered();
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        ui.label(t("models-cs-of-the-estimates"));
        checkboxes(
            ui,
            &CS_STATISTICS[..statistics],
            &mut d.statistics[..statistics],
        );
        choice(
            ui,
            t("models-cs-test-statistic"),
            &CS_TESTS,
            &mut d.test_type,
        );
        choice(
            ui,
            t("models-cs-p-adjustment"),
            &CS_ADJUSTMENTS,
            &mut d.adjustment,
        );
    });
    if !ordinal {
        egui::CollapsingHeader::new(t("models-tests")).show(ui, |ui| {
            if !cox {
                ui.weak(t("models-cs-intercept-first"));
            }
            ui.weak(t("models-cs-end-row-value"));
            tests_editor(ui, &mut d.tests);
        });
    }
    if d.logistic {
        egui::CollapsingHeader::new(t("models-cs-odds-ratios")).show(ui, |ui| {
            odds_editor(ui, d);
        });
    } else if !cox {
        egui::CollapsingHeader::new(t("models-cs-em-means")).show(ui, |ui| {
            means_editor(
                ui,
                &d.factors,
                &d.covariates,
                &mut d.means,
                &mut d.means_at,
                &CS_CONTRASTS,
                &[],
            );
        });
    }
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        field(
            ui,
            t("models-confidence-interval-percent"),
            &mut d.ci_level,
            50.0,
        );
        field(ui, t("models-cs-df-field"), &mut d.df, 50.0);
        if let Some(c) = &mut d.cox {
            choice(ui, t("models-cs-tied-times"), &COX_TIES, &mut c.ties);
        }
        if d.logistic || cox {
            field(ui, t("models-maximum-iterations"), &mut d.iterations, 50.0);
            field(ui, t("models-cs-max-step-halving"), &mut d.halvings, 50.0);
            field(
                ui,
                t("models-cs-parameter-convergence"),
                &mut d.pconverge,
                80.0,
            );
            field(
                ui,
                t("models-cs-loglik-convergence"),
                &mut d.lconverge,
                80.0,
            );
        }
        if d.logistic {
            field(ui, t("models-cs-separation-from"), &mut d.separation, 50.0);
        }
        ui.checkbox(&mut d.include, t("models-cs-user-missing-valid"));
    });
    if let Some(o) = &mut d.ordinal {
        egui::CollapsingHeader::new(t("models-cs-parallel-lines")).show(ui, |ui| {
            checkboxes(ui, &ORDINAL_PARALLEL, &mut o.parallel);
        });
    }
    egui::CollapsingHeader::new(t("models-cs-subpopulation")).show(ui, |ui| {
        target_one(ui, t("models-variable"), &mut d.domain, picked);
        field(ui, t("models-value"), &mut d.domain_value, 80.0);
    });
    if let Some(c) = &mut d.cox {
        cox_sections(ui, c, &d.factors, picked);
        return;
    }
    egui::CollapsingHeader::new(t("models-output")).show(ui, |ui| {
        checkboxes(ui, &CS_PRINT[..tables], &mut d.print[..tables]);
        if d.logistic {
            ui.horizontal(|ui| {
                ui.label(t("models-cs-history-every"));
                small_field(ui, d.print[7], &mut d.history);
            });
        }
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        if let Some(o) = &mut d.ordinal {
            for (i, (_, label)) in ORDINAL_SAVE.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut o.save[i], t(label));
                    ui.label(if i < 2 {
                        t("models-cs-root")
                    } else {
                        t("models-surv-name")
                    });
                    small_field(ui, o.save[i], &mut o.save_names[i]);
                    if i < 2 {
                        ui.label(t("models-cs-how-many"));
                        let count = if i == 0 {
                            &mut o.cumulative_count
                        } else {
                            &mut o.category_count
                        };
                        small_field(ui, o.save[i], count);
                    }
                });
            }
            return;
        }
        let options = if d.logistic { LOGISTIC_SAVE } else { GLM_SAVE };
        for (i, (_, label)) in options.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.save[i], t(label));
                ui.label(if d.logistic && i == 0 {
                    t("models-cs-root")
                } else {
                    t("models-surv-name")
                });
                small_field(ui, d.save[i], &mut d.save_names[i]);
            });
        }
        if d.logistic {
            ui.horizontal(|ui| {
                ui.label(t("models-cs-first-probabilities"));
                small_field(ui, d.save[0], &mut d.probabilities);
            });
        }
    });
}

/// The sections only CSCOXREG has: the tables, the baseline functions with their plots and
/// patterns, and the saved variables.
fn cox_sections(ui: &mut Ui, c: &mut CsCox, factors: &[String], picked: &mut Vec<String>) {
    egui::CollapsingHeader::new(t("models-output")).show(ui, |ui| {
        checkboxes(ui, &COX_PRINT, &mut c.print);
        ui.horizontal(|ui| {
            ui.label(t("models-cs-history-every"));
            small_field(ui, c.print[7], &mut c.history);
        });
    });
    egui::CollapsingHeader::new(t("models-cs-baseline-functions")).show(ui, |ui| {
        choice(
            ui,
            t("models-cs-estimated-by"),
            &COX_BASELINES,
            &mut c.baseline,
        );
        choice(
            ui,
            t("models-cs-interval-on"),
            &COX_INTERVALS,
            &mut c.interval,
        );
        ui.label(t("models-plots"));
        checkboxes(ui, &COX_PLOTS, &mut c.plots);
        ui.checkbox(&mut c.plot_ci, t("models-cs-with-ci"));
        ui.separator();
        ui.label(t("models-cs-pattern-curves"));
        ui.weak(t("models-cs-pattern-hint"));
        ui.add(
            TextEdit::multiline(&mut c.pattern)
                .desired_rows(2)
                .desired_width(200.0),
        );
        target_one(ui, t("models-cs-line-per-level"), &mut c.pattern_by, picked);
        if !c.pattern_by.is_empty() && !factors.contains(&c.pattern_by) {
            ui.weak(t("models-cs-pick-factor"));
        }
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        save_fields(ui, &COX_SAVE, &mut c.save, &mut c.save_names);
        ui.weak(t("models-cs-first-three-root"));
    });
}

/// Odds ratios, each of one factor (against a reference level) or covariate (by its changes),
/// with the values the other variables are held at.
fn odds_editor(ui: &mut Ui, d: &mut SampleModel) {
    let model = d.model_variables();
    let mut remove = None;
    for (i, o) in d.odds.iter_mut().enumerate() {
        ui.push_id(("odds", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-cs-odds-ratio", &[("n", (i + 1).into())]));
                let shown = match o.variable.as_str() {
                    "" => t("models-cs-choose"),
                    v => v,
                };
                ComboBox::new("variable", "")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for n in &model {
                            let chosen =
                                ui.selectable_value(&mut o.variable, n.clone(), n.as_str());
                            // a new variable starts from its default level and no changes
                            if chosen.changed() {
                                o.level = 0;
                                o.reference.clear();
                                o.covariate = d.covariates.contains(n);
                            }
                        }
                    });
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            if o.variable.is_empty() {
                return;
            }
            if d.covariates.contains(&o.variable) {
                field(ui, t("models-cs-changes"), &mut o.reference, 80.0);
            } else {
                ui.push_id("reference", |ui| {
                    level_choice(
                        ui,
                        t("models-cs-reference"),
                        false,
                        &mut o.level,
                        &mut o.reference,
                    );
                });
            }
            o.control.retain(|h| model.contains(&h.name));
            let others: Vec<&String> = model.iter().filter(|n| **n != o.variable).collect();
            if !others.is_empty() {
                ui.label(t("models-cs-others-held"));
            }
            for n in others {
                let at = match o.control.iter().position(|h| &h.name == n) {
                    Some(at) => at,
                    None => {
                        o.control.push(Held {
                            name: n.clone(),
                            covariate: d.covariates.contains(n),
                            ..Default::default()
                        });
                        o.control.len() - 1
                    }
                };
                let covariate = d.covariates.contains(n);
                let h = &mut o.control[at];
                ui.push_id(("control", n), |ui| {
                    level_choice(ui, n, covariate, &mut h.level, &mut h.value);
                });
            }
        });
    }
    if let Some(i) = remove {
        d.odds.remove(i);
    }
    if ui.small_button(t("models-cs-add-odds-ratio")).clicked() {
        d.odds.push(OddsRatio::default());
    }
}

/// The highest or lowest level of a factor or a value typed for it; for a covariate its mean
/// or a value.
fn level_choice(ui: &mut Ui, label: &str, covariate: bool, level: &mut usize, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        if covariate {
            ui.radio_value(level, 0, t("models-mean"));
        } else {
            ui.radio_value(level, 0, t(CS_LEVELS[0]));
            ui.radio_value(level, 1, t(CS_LEVELS[1]));
        }
        ui.radio_value(level, 2, t(CS_LEVELS[2]));
        small_field(ui, *level == 2, value);
    });
}
