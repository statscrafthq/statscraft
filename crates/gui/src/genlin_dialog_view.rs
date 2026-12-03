//! Drawing of the Generalized Linear Models dialog.

use crate::advanced_dialogs::{NOMREG_BASES, forget_old_covariates, forget_old_factors};
use crate::advanced_dialogs_view::{means_editor, terms_editor};
use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::genlin_dialog::{
    GENLIN_ADJUSTMENTS, GENLIN_ANALYSES, GENLIN_CONTRASTS, GENLIN_CORRELATIONS,
    GENLIN_DISTRIBUTIONS, GENLIN_LINKS, GENLIN_METHODS, GENLIN_MODELS, GENLIN_ORDERS, GENLIN_PRINT,
    GENLIN_SAVE, GENLIN_SCALES, GeneralizedLinear, PRINT_HISTORY,
};
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};
use statscraft_syntax::{GenlinDistribution, GenlinLink};

pub fn genlin(ui: &mut Ui, d: &mut GeneralizedLinear, picked: &mut Vec<String>) {
    ui.horizontal(|ui| {
        ui.label(t("models-genlin-response"));
        if ui
            .radio(!d.events, t("models-genlin-one-dependent"))
            .clicked()
        {
            d.set_events(false);
        }
        if ui
            .radio(d.events, t("models-genlin-events-out-of-trials"))
            .clicked()
            && !d.events
        {
            d.set_events(true);
        }
    });
    if d.events {
        target_one(ui, t("models-genlin-events"), &mut d.dependent, picked);
        ui.horizontal(|ui| {
            ui.label(t("models-genlin-trials"));
            ui.radio_value(&mut d.trials_by_variable, true, t("models-variable"));
            ui.radio_value(
                &mut d.trials_by_variable,
                false,
                t("models-genlin-same-number"),
            );
            small_field(ui, !d.trials_by_variable, &mut d.trials);
        });
        ui.add_enabled_ui(d.trials_by_variable, |ui| {
            target_one(
                ui,
                t("models-genlin-trials-variable"),
                &mut d.trials_variable,
                picked,
            );
        });
    } else {
        target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
    }
    ui.horizontal(|ui| {
        ui.label(t("models-genlin-distribution"));
        let mut chosen = d.distribution;
        ComboBox::new("distribution", "")
            .selected_text(t(GENLIN_DISTRIBUTIONS[chosen].1))
            .show_ui(ui, |ui| {
                for (i, (_, label)) in GENLIN_DISTRIBUTIONS.iter().enumerate() {
                    ui.add_enabled_ui(d.distribution_allowed(i), |ui| {
                        ui.selectable_value(&mut chosen, i, t(label));
                    });
                }
            });
        if chosen != d.distribution {
            d.set_distribution(chosen);
        }
    });
    if matches!(
        GENLIN_DISTRIBUTIONS[d.distribution].0,
        GenlinDistribution::NegativeBinomial(_)
    ) {
        ui.horizontal(|ui| {
            ui.label("k");
            ui.radio_value(&mut d.estimate_k, false, t("models-value"));
            small_field(ui, !d.estimate_k, &mut d.k);
            ui.radio_value(&mut d.estimate_k, true, t("models-genlin-estimated"));
        });
    }
    ui.horizontal(|ui| {
        ui.label(t("models-genlin-link"));
        ComboBox::new("link", "")
            .selected_text(t(GENLIN_LINKS[d.link].1))
            .show_ui(ui, |ui| {
                for i in d.links() {
                    ui.selectable_value(&mut d.link, i, t(GENLIN_LINKS[i].1));
                }
            });
        if matches!(
            GENLIN_LINKS[d.link].0,
            GenlinLink::Power(_) | GenlinLink::OddsPower(_)
        ) {
            ui.label(t("models-genlin-exponent"));
            small_field(ui, true, &mut d.power);
        }
    });
    if d.categorical() && GENLIN_DISTRIBUTIONS[d.distribution].0 == GenlinDistribution::Binomial {
        ui.horizontal(|ui| {
            ui.label(t("models-reference-category"));
            for (i, label) in NOMREG_BASES.iter().enumerate() {
                ui.radio_value(&mut d.reference, i, t(label));
            }
            small_field(ui, d.reference == 2, &mut d.reference_value);
        });
    } else if d.categorical() {
        choice(
            ui,
            t("models-genlin-category-order"),
            &GENLIN_ORDERS,
            &mut d.order,
        );
    }
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    forget_old_factors(&d.factors, &mut d.means);
    target_list(ui, t("models-covariates"), &mut d.covariates, picked);
    forget_old_covariates(&d.covariates, &mut d.means_at);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-model")).show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, label) in GENLIN_MODELS.iter().enumerate() {
                ui.radio_value(&mut d.model, i, t(label));
            }
        });
        ui.add_enabled_ui(d.model == 2, |ui| {
            let model = d.model_variables();
            terms_editor(ui, "model", &model, &mut d.terms);
        });
        // the ordinal multinomial always fits its thresholds
        let optional = d.intercept_optional();
        let mut forced = true;
        let intercept = if optional {
            &mut d.intercept
        } else {
            &mut forced
        };
        ui.add_enabled_ui(optional, |ui| {
            ui.checkbox(intercept, t("models-genlin-intercept-in-model"));
        });
        target_one(ui, t("models-genlin-offset"), &mut d.offset, picked);
        target_one(
            ui,
            t("models-genlin-scale-weight"),
            &mut d.scale_weight,
            picked,
        );
    });
    egui::CollapsingHeader::new(t("models-genlin-repeated-measures"))
        .show(ui, |ui| repeated(ui, d, picked));
    egui::CollapsingHeader::new(t("models-estimation")).show(ui, |ui| {
        ui.horizontal(|ui| {
            choice(ui, t("models-method"), &GENLIN_METHODS, &mut d.method);
            if d.method == 0 {
                ui.label(t("models-genlin-fisher-iterations"));
                small_field(ui, true, &mut d.fisher_iterations);
            }
        });
        ui.horizontal(|ui| {
            choice(
                ui,
                t("models-genlin-scale-parameter"),
                &GENLIN_SCALES,
                &mut d.scale,
            );
            small_field(ui, d.scale == 3, &mut d.scale_value);
        });
        // under repeated measures the covariance is chosen in their section
        ui.add_enabled_ui(!d.repeated, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("models-genlin-covariance-matrix"));
                ui.radio_value(&mut d.robust, false, t("models-genlin-model-based"));
                ui.radio_value(&mut d.robust, true, t("models-genlin-robust"));
            });
        });
        field(
            ui,
            t("models-confidence-interval-percent"),
            &mut d.ci_level,
            50.0,
        );
        ui.add_enabled_ui(d.profile_offered(), |ui| {
            ui.horizontal(|ui| {
                ui.label(t("models-genlin-ci-type"));
                ui.radio_value(&mut d.profile, false, "Wald");
                ui.radio_value(&mut d.profile, true, t("models-genlin-profile-likelihood"));
            });
            ui.horizontal(|ui| {
                ui.label(t("models-genlin-profile-tolerance"));
                small_field(ui, d.profile, &mut d.profile_tolerance);
            });
        });
        // with repeated measures these settle the starting model only
        let (iterations, convergence) = match d.repeated {
            true => (
                t("models-genlin-start-iterations"),
                t("models-genlin-start-convergence"),
            ),
            false => (
                t("models-maximum-iterations"),
                t("models-genlin-parameter-convergence"),
            ),
        };
        field(ui, iterations, &mut d.iterations, 50.0);
        field(ui, t("models-genlin-step-halving"), &mut d.halvings, 50.0);
        field(ui, convergence, &mut d.convergence, 80.0);
        ui.horizontal(|ui| {
            ui.label(t("models-genlin-log-likelihood"));
            ui.radio_value(&mut d.kernel, false, t("models-genlin-full"));
            ui.radio_value(&mut d.kernel, true, t("models-genlin-kernel"));
        });
        field(ui, t("models-genlin-initial-values"), &mut d.initial, 200.0);
    });
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        ui.horizontal(|ui| {
            choice(
                ui,
                t("models-genlin-tests-of-effects"),
                &GENLIN_ANALYSES,
                &mut d.analysis,
            );
            // estimating equations have Wald tests only; a tick stays removable
            ui.add_enabled(
                !d.repeated || d.likelihood_ratio,
                egui::Checkbox::new(&mut d.likelihood_ratio, t("models-genlin-likelihood-ratio")),
            );
        });
        let mut print = GENLIN_PRINT;
        if d.repeated {
            print[0].1 = "models-genlin-print-cps-repeated";
            // the estimating equations have no omnibus test
            print[4].1 = "models-genlin-tests-of-effects";
        }
        checkboxes(ui, &print, &mut d.print);
        ui.add_enabled_ui(d.print[5], |ui| {
            ui.checkbox(&mut d.exponentiated, t("models-genlin-exponentiated"));
        });
        ui.horizontal(|ui| {
            ui.label(t("models-genlin-history-every"));
            small_field(ui, d.print[PRINT_HISTORY], &mut d.history);
        });
        if d.repeated {
            ui.checkbox(&mut d.working_corr, t("models-genlin-working-corr-matrix"));
        }
    });
    egui::CollapsingHeader::new(t("models-genlin-em-means")).show(ui, |ui| {
        if !d.means_allowed() {
            ui.weak(t("models-genlin-means-not-multinomial"));
        }
        // left enabled while tables remain, so they can be removed
        ui.add_enabled_ui(d.means_allowed() || !d.means.is_empty(), |ui| {
            means_editor(
                ui,
                &d.factors,
                &d.covariates,
                &mut d.means,
                &mut d.means_at,
                &GENLIN_CONTRASTS,
                &GENLIN_ADJUSTMENTS,
            );
            ui.checkbox(&mut d.transformed, t("models-genlin-means-linear-scale"));
        });
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        let allowed = d.saves_allowed();
        egui::Grid::new("save").num_columns(2).show(ui, |ui| {
            for (i, ((_, label), flag)) in GENLIN_SAVE.iter().zip(&mut d.save).enumerate() {
                // a tick stays removable after the distribution changed
                ui.add_enabled(allowed[i] || *flag, egui::Checkbox::new(flag, t(label)));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    });
    egui::CollapsingHeader::new(t("models-genlin-missing-values")).show(ui, |ui| {
        ui.checkbox(&mut d.include, t("models-genlin-factor-missing-valid"));
    });
}

/// Repeated measures of subjects, fitted by generalized estimating equations.
fn repeated(ui: &mut Ui, d: &mut GeneralizedLinear, picked: &mut Vec<String>) {
    ui.checkbox(&mut d.repeated, t("models-genlin-repeated-gee"));
    ui.add_enabled_ui(d.repeated, |ui| {
        target_list(
            ui,
            t("models-genlin-subject-variables"),
            &mut d.subjects,
            picked,
        );
        target_list(
            ui,
            t("models-genlin-within-variables"),
            &mut d.within,
            picked,
        );
        ui.weak(t("models-genlin-subjects-are-categories"));
        if !d.sort {
            ui.weak(t("models-genlin-without-sorting"));
        }
        ui.checkbox(&mut d.sort, t("models-genlin-sort-cases"));
        ui.horizontal(|ui| {
            choice(
                ui,
                t("models-genlin-working-corr"),
                &GENLIN_CORRELATIONS,
                &mut d.correlation,
            );
            if GENLIN_CORRELATIONS[d.correlation].0 == "MDEPENDENT" {
                ui.label("m");
                small_field(ui, true, &mut d.m);
            }
        });
        if GENLIN_CORRELATIONS[d.correlation].0 == "FIXED" {
            field(ui, t("models-genlin-below-diagonal"), &mut d.fixed, 200.0);
        }
        ui.checkbox(&mut d.adjust, t("models-genlin-adjust-corr"));
        ui.horizontal(|ui| {
            ui.label(t("models-genlin-covariance-matrix"));
            ui.radio_value(&mut d.gee_robust, true, t("models-genlin-robust"));
            ui.radio_value(&mut d.gee_robust, false, t("models-genlin-model-based"));
        });
        field(
            ui,
            t("models-maximum-iterations"),
            &mut d.gee_iterations,
            50.0,
        );
        field(ui, t("models-genlin-update-every"), &mut d.update, 50.0);
        ui.horizontal(|ui| {
            ui.label(t("models-genlin-parameter-convergence"));
            ui.add(egui::TextEdit::singleline(&mut d.gee_convergence).desired_width(80.0));
            ui.radio_value(&mut d.gee_relative, false, t("models-genlin-absolute"));
            ui.radio_value(&mut d.gee_relative, true, t("models-genlin-relative"));
        });
        field(
            ui,
            t("models-genlin-hessian-convergence"),
            &mut d.hessian,
            80.0,
        );
    });
}
