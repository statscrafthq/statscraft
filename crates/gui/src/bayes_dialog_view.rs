//! Drawing of the Bayesian Statistics dialogs.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::bayes_dialog::{
    BAYES_ANALYSES, BAYES_CELLS, BAYES_COUNT_MODELS, BAYES_FACTORS, BAYES_G_PRIORS,
    BAYES_GROUP_PRIORS, BAYES_LINEAR_PRIORS, BAYES_MARGINS, BAYES_REPEATED_FACTORS, BAYES_SAVE,
    BAYES_SELECTS, BAYES_SUCCESSES, BAYES_TABLE_PRIORS, BAYES_VARIANCE_PRIORS, BayesKind, Bayesian,
    COUNT_MULTINOMIAL, COUNT_NONPARAMETRIC, COUNT_POISSON, FTestRow, G_HYPER, G_ROUDER, G_ZELLNER,
    GONEN, GROUP_INVCHISQ, HYPER, SELECT_CUTPOINT, SUCCESS_CUTPOINT, SUCCESS_LEVEL,
    variance_parameters,
};
use crate::i18n::{t, t_args};
use crate::stats_dialogs_view::small_field;
use crate::survival_dialog_view::save_fields;
use eframe::egui::{self, Checkbox, TextEdit, Ui};

pub fn bayes(ui: &mut Ui, d: &mut Bayesian, picked: &mut Vec<String>) {
    match d.kind {
        BayesKind::Related => pairs(ui, &mut d.pairs, picked),
        BayesKind::Correlation => {
            target_list(ui, t("models-variables"), &mut d.variables, picked);
            ui.weak(t("models-bayes-paired-hint"));
        }
        BayesKind::Normal | BayesKind::Binomial | BayesKind::Poisson | BayesKind::Independent => {
            target_list(
                ui,
                t("models-bayes-test-variables"),
                &mut d.variables,
                picked,
            )
        }
        BayesKind::Anova => {
            target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
            target_one(ui, t("models-bayes-factor-variable"), &mut d.group, picked);
        }
        BayesKind::Regression => {
            target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
            target_list(ui, t("models-factors"), &mut d.factors, picked);
            target_list(ui, t("models-covariates"), &mut d.covariates, picked);
        }
        BayesKind::Repeated => {
            target_list(
                ui,
                t("models-bayes-repeated-variables"),
                &mut d.variables,
                picked,
            );
            ui.weak(t("models-bayes-repeated-hint"));
        }
        BayesKind::Loglinear => {
            target_one(ui, t("models-bayes-rows"), &mut d.row, picked);
            target_one(ui, t("models-bayes-columns"), &mut d.column, picked);
        }
    }
    if d.kind == BayesKind::Independent {
        groups(ui, d, picked);
    }
    if matches!(
        d.kind,
        BayesKind::Anova | BayesKind::Regression | BayesKind::Repeated
    ) {
        target_one(
            ui,
            t("models-bayes-regression-weight"),
            &mut d.weight,
            picked,
        );
    }
    ui.add_space(6.0);
    choice(
        ui,
        t("models-bayes-analysis"),
        &BAYES_ANALYSES,
        &mut d.analysis,
    );
    match d.kind {
        BayesKind::Normal | BayesKind::Related => normal(ui, d),
        BayesKind::Binomial | BayesKind::Poisson => counts(ui, d),
        BayesKind::Independent => independent(ui, d),
        BayesKind::Correlation => correlation(ui, d),
        BayesKind::Anova | BayesKind::Regression => linear(ui, d, picked),
        BayesKind::Repeated => repeated(ui, d, picked),
        BayesKind::Loglinear => loglinear(ui, d),
    }
    egui::CollapsingHeader::new(t("models-criteria")).show(ui, |ui| {
        field(
            ui,
            t("models-bayes-credible-interval"),
            &mut d.ci_level,
            50.0,
        );
        if d.numerical_offered() {
            field(ui, t("models-bayes-tolerance"), &mut d.tolerance, 80.0);
            field(
                ui,
                t("models-bayes-most-iterations"),
                &mut d.max_iterations,
                60.0,
            );
        }
        if d.monte_carlo_offered() {
            ui.checkbox(&mut d.monte_carlo, t("models-bayes-factor-by-mc"));
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-draws"));
                small_field(ui, d.monte_carlo, &mut d.mc_samples);
                ui.label(t("models-seed-empty-random"));
                small_field(ui, d.monte_carlo, &mut d.seed);
            });
        }
        let label = match d.kind {
            BayesKind::Correlation => t("models-bayes-listwise-pairs"),
            _ => t("models-bayes-listwise-tests"),
        };
        if d.missing_offered() {
            ui.checkbox(&mut d.listwise, label);
        }
    });
}

/// A text field that can be switched off, with a label in front.
fn wide_field(ui: &mut Ui, on: bool, label: &str, text: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add_enabled(on, TextEdit::singleline(text).desired_width(160.0));
    });
}

/// The Bayes factor, prior and plots of a one-way ANOVA or a regression, and the predictions,
/// saved values and F tests of a regression.
fn linear(ui: &mut Ui, d: &mut Bayesian, picked: &mut Vec<String>) {
    let regression = d.kind == BayesKind::Regression;
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            choice(
                ui,
                t("models-bayes-prior-on-g"),
                &BAYES_G_PRIORS,
                &mut d.factor,
            );
            ui.horizontal(|ui| match d.factor {
                G_ZELLNER => {
                    ui.label("g");
                    small_field(ui, true, &mut d.g);
                }
                G_HYPER => {
                    ui.label(t("models-bayes-a-above-2"));
                    small_field(ui, true, &mut d.hyper);
                }
                G_ROUDER => {
                    ui.label(t("models-scale"));
                    small_field(ui, true, &mut d.rouder);
                }
                _ => {}
            });
            if regression {
                ui.checkbox(&mut d.compare_full, t("models-bayes-compare-full"));
            }
        });
    });
    egui::CollapsingHeader::new(t("models-prior")).show(ui, |ui| {
        ui.add_enabled_ui(d.linear_prior_used(), |ui| {
            choice(
                ui,
                t("models-prior"),
                &BAYES_LINEAR_PRIORS,
                &mut d.variance_prior,
            );
            let on = d.variance_prior == 1;
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-error-variance-shape"));
                small_field(ui, on, &mut d.prior_a);
                ui.label(t("models-bayes-scale-lower"));
                small_field(ui, on, &mut d.prior_b);
            });
            wide_field(ui, on, t("models-bayes-means"), &mut d.prior_mean);
            wide_field(ui, on, t("models-bayes-matrix"), &mut d.vmatrix);
            ui.weak(match regression {
                true => t("models-bayes-means-hint-regression"),
                false => t("models-bayes-means-hint-anova"),
            });
            ui.weak(t("models-bayes-matrix-hint"));
        });
    });
    egui::CollapsingHeader::new(t("models-plots")).show(ui, |ui| {
        if regression {
            target_list(ui, t("models-bayes-parameters-of"), &mut d.plotted, picked);
            let factor_plotted = d.plotted.iter().any(|n| d.factors.contains(n));
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-categories-per-factor"));
                small_field(ui, factor_plotted, &mut d.max_category);
            });
            ui.checkbox(&mut d.plot_intercept, t("models-bayes-intercept"));
        } else {
            wide_field(
                ui,
                true,
                t("models-bayes-group-means-of"),
                &mut d.plot_values,
            );
            ui.weak(t("models-bayes-group-means-hint"));
        }
        ui.checkbox(&mut d.plot_error, t("models-bayes-error-variance"));
        if regression {
            let predicting = d.predicting();
            ui.add_enabled(
                predicting,
                Checkbox::new(
                    &mut d.plot_prediction,
                    t("models-bayes-predictive-distribution"),
                ),
            );
        }
    });
    if !regression {
        return;
    }
    egui::CollapsingHeader::new(t("models-bayes-prediction")).show(ui, |ui| {
        let model: Vec<String> = d.model().cloned().collect();
        for name in model {
            let typed = d.predict.entry(name.clone()).or_default();
            field(ui, &name, typed, 80.0);
        }
        ui.weak(t("models-bayes-prediction-hint"));
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        save_fields(ui, &BAYES_SAVE, &mut d.save, &mut d.save_names);
    });
    egui::CollapsingHeader::new(t("models-bayes-f-tests"))
        .show(ui, |ui| ftests(ui, &mut d.ftests, picked));
}

/// The F tests of a regression, each with its own variables.
fn ftests(ui: &mut Ui, tests: &mut Vec<FTestRow>, picked: &mut Vec<String>) {
    let mut remove = None;
    for (i, test) in tests.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-bayes-test-n", &[("number", (i + 1).into())]));
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            field(ui, t("models-label"), &mut test.label, 120.0);
            target_list(ui, t("models-variables"), &mut test.variables, picked);
            ui.checkbox(&mut test.intercept, t("models-bayes-with-intercept"));
            field(ui, t("models-bayes-test-values"), &mut test.values, 120.0);
        });
    }
    if let Some(i) = remove {
        tests.remove(i);
    }
    if ui.button(t("models-bayes-add-test")).clicked() {
        tests.push(FTestRow::default());
    }
    ui.weak(t("models-bayes-test-values-hint"));
}

/// The Bayes factor and plots of repeated measures.
fn repeated(ui: &mut Ui, d: &mut Bayesian, picked: &mut Vec<String>) {
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            choice(
                ui,
                t("models-method"),
                &BAYES_REPEATED_FACTORS,
                &mut d.factor,
            );
            let on = d.draws_used();
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-draws"));
                small_field(ui, on, &mut d.mc_samples);
                ui.label(t("models-seed-empty-random"));
                small_field(ui, on, &mut d.seed);
            });
        });
    });
    egui::CollapsingHeader::new(t("models-plots")).show(ui, |ui| {
        target_list(
            ui,
            t("models-bayes-posterior-means-of"),
            &mut d.plotted,
            picked,
        );
    });
}

/// The pairs of a related-samples test, each added from two picked variables.
fn pairs(ui: &mut Ui, list: &mut Vec<(String, String)>, picked: &mut Vec<String>) {
    ui.strong(t("models-bayes-pairs"));
    let mut remove = None;
    for (i, (a, b)) in list.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(t_args(
                "models-bayes-pair",
                &[("a", a.as_str().into()), ("b", b.as_str().into())],
            ));
            if ui
                .small_button("\u{d7}")
                .on_hover_text(t("models-remove"))
                .clicked()
            {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if ui
        .add_enabled(
            picked.len() >= 2,
            egui::Button::new(t("models-bayes-add-pair-button")),
        )
        .clicked()
    {
        let first = picked.remove(0);
        list.push((first, picked.remove(0)));
    }
}

/// The grouping variable and how it splits the cases into two groups.
fn groups(ui: &mut Ui, d: &mut Bayesian, picked: &mut Vec<String>) {
    target_one(
        ui,
        t("models-bayes-grouping-variable"),
        &mut d.group,
        picked,
    );
    choice(ui, t("models-bayes-groups"), &BAYES_SELECTS, &mut d.select);
    ui.horizontal(|ui| match d.select {
        0 => {
            ui.label(t("models-bayes-group-1"));
            small_field(ui, true, &mut d.level1);
            ui.label(t("models-bayes-group-2"));
            small_field(ui, true, &mut d.level2);
        }
        SELECT_CUTPOINT => {
            ui.label(t("models-bayes-cut-point"));
            small_field(ui, true, &mut d.cutpoint);
        }
        _ => {}
    });
    ui.weak(t("models-bayes-difference-hint"));
}

/// The test and the priors of a normal mean, one sample or the differences of pairs.
fn normal(ui: &mut Ui, d: &mut Bayesian) {
    egui::CollapsingHeader::new(t("models-bayes-test")).show(ui, |ui| {
        field(
            ui,
            t("models-bayes-known-variance"),
            &mut d.known_variance,
            60.0,
        );
        ui.add_enabled_ui(d.factor(), |ui| {
            field(ui, t("models-bayes-test-value"), &mut d.null, 60.0);
            field(ui, t("models-bayes-g-alternative"), &mut d.g, 60.0);
        });
        ui.weak(t("models-bayes-test-hint"));
    });
    let known = !d.known_variance.trim().is_empty();
    egui::CollapsingHeader::new(t("models-prior")).show(ui, |ui| {
        ui.add_enabled_ui(d.posterior(), |ui| {
            ui.add_enabled_ui(!known, |ui| {
                choice(
                    ui,
                    t("models-variance"),
                    &BAYES_VARIANCE_PRIORS,
                    &mut d.variance_prior,
                );
                let count = variance_parameters(d.variance_prior);
                ui.horizontal(|ui| {
                    ui.label(t("models-bayes-parameters"));
                    small_field(ui, count > 0, &mut d.prior_a);
                    small_field(ui, count > 1, &mut d.prior_b);
                });
            });
            let used = d.mean_prior_used();
            ui.add_enabled(
                used,
                Checkbox::new(&mut d.normal_mean, t("models-bayes-normal-prior-mean")),
            );
            ui.horizontal(|ui| {
                let on = used && d.normal_mean;
                ui.label(t("models-mean"));
                small_field(ui, on, &mut d.prior_mean);
                ui.label(t("models-variance"));
                small_field(ui, on && known, &mut d.prior_mean_variance);
                ui.label("Kappa");
                let kappa = d.kappa_used();
                small_field(ui, kappa, &mut d.kappa);
            });
            ui.weak(t("models-bayes-mean-prior-hint"));
        });
    });
}

/// The success values and the beta or gamma priors of a proportion or a rate.
fn counts(ui: &mut Ui, d: &mut Bayesian) {
    if d.kind == BayesKind::Binomial {
        choice(
            ui,
            t("models-bayes-success"),
            &BAYES_SUCCESSES,
            &mut d.success,
        );
        if matches!(d.success, SUCCESS_CUTPOINT | SUCCESS_LEVEL) {
            field(
                ui,
                t("models-bayes-cut-point-or-values"),
                &mut d.success_value,
                120.0,
            );
            ui.weak(t("models-bayes-string-values-hint"));
        }
    }
    let (what, conjugate) = match d.kind {
        BayesKind::Binomial => (
            t("models-bayes-beta-prior"),
            t("models-bayes-conjugate-beta-prior"),
        ),
        _ => (
            t("models-bayes-gamma-prior"),
            t("models-bayes-conjugate-gamma-prior"),
        ),
    };
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            ui.label(what);
            field(ui, t("models-bayes-under-null"), &mut d.null_prior, 80.0);
            field(
                ui,
                t("models-bayes-under-alternative"),
                &mut d.alter_prior,
                80.0,
            );
        });
    });
    egui::CollapsingHeader::new(t("models-prior")).show(ui, |ui| {
        ui.add_enabled_ui(d.posterior(), |ui| {
            field(ui, conjugate, &mut d.conjugate, 80.0);
        });
    });
}

/// The variances, the priors of two group means and the Bayes factor of their difference.
fn independent(ui: &mut Ui, d: &mut Bayesian) {
    egui::CollapsingHeader::new(t("models-prior")).show(ui, |ui| {
        ui.add_enabled_ui(d.posterior(), |ui| {
            ui.checkbox(
                &mut d.known_variances,
                t("models-bayes-known-group-variances"),
            );
            ui.horizontal(|ui| {
                small_field(ui, d.known_variances, &mut d.variance1);
                small_field(ui, d.known_variances, &mut d.variance2);
            });
            ui.add_enabled_ui(!d.known_variances, |ui| {
                ui.checkbox(
                    &mut d.equal_variances,
                    t("models-bayes-equal-group-variances"),
                );
                ui.add_enabled_ui(d.equal_variances, |ui| {
                    choice(
                        ui,
                        t("models-variance"),
                        &BAYES_GROUP_PRIORS,
                        &mut d.variance_prior,
                    );
                    let on = d.variance_prior == GROUP_INVCHISQ;
                    ui.horizontal(|ui| {
                        ui.label(t("models-bayes-parameters"));
                        small_field(ui, on, &mut d.prior_a);
                        small_field(ui, on, &mut d.prior_b);
                    });
                });
            });
            ui.add_enabled_ui(d.known_variances, |ui| {
                ui.checkbox(&mut d.normal_mean, t("models-bayes-normal-priors-groups"));
                ui.horizontal(|ui| {
                    ui.label(t("models-bayes-means"));
                    small_field(ui, d.normal_mean, &mut d.group_means[0]);
                    small_field(ui, d.normal_mean, &mut d.group_means[1]);
                    ui.label(t("models-bayes-variances"));
                    small_field(ui, d.normal_mean, &mut d.group_means[2]);
                    small_field(ui, d.normal_mean, &mut d.group_means[3]);
                });
            });
            ui.weak(t("models-bayes-unequal-hint"));
        });
    });
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            choice(ui, t("models-method"), &BAYES_FACTORS, &mut d.factor);
            ui.horizontal(|ui| match d.factor {
                GONEN => {
                    ui.label(t("models-mean"));
                    small_field(ui, true, &mut d.gonen_mean);
                    ui.label(t("models-variance"));
                    small_field(ui, true, &mut d.gonen_variance);
                }
                HYPER => {
                    ui.label(t("models-bayes-a-hyper-prior"));
                    small_field(ui, true, &mut d.hyper);
                }
                _ => {
                    ui.label(t("models-scale"));
                    small_field(ui, true, &mut d.rouder);
                }
            });
        });
    });
}

fn correlation(ui: &mut Ui, d: &mut Bayesian) {
    egui::CollapsingHeader::new(t("models-prior")).show(ui, |ui| {
        ui.add_enabled_ui(d.posterior(), |ui| {
            field(ui, t("models-bayes-power-c"), &mut d.cvalue, 60.0);
            ui.weak(t("models-bayes-power-c-hint"));
        });
    });
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.fraction, false, "JZS");
                ui.radio_value(&mut d.fraction, true, t("models-bayes-fractional"));
            });
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-fraction"));
                small_field(ui, d.fraction, &mut d.fraction_value);
                ui.label(t("models-bayes-null-correlation"));
                small_field(ui, d.fraction, &mut d.fraction_null);
            });
        });
    });
}

/// The Bayes factor, posterior draws and crosstab of a two-way table.
fn loglinear(ui: &mut Ui, d: &mut Bayesian) {
    egui::CollapsingHeader::new(t("models-bayes-factor")).show(ui, |ui| {
        ui.add_enabled_ui(d.factor(), |ui| {
            choice(
                ui,
                t("models-model"),
                &BAYES_COUNT_MODELS,
                &mut d.count_model,
            );
            ui.add_enabled_ui(d.count_model != COUNT_POISSON, |ui| {
                choice(
                    ui,
                    t("models-bayes-fixed-by-design"),
                    &BAYES_MARGINS,
                    &mut d.margin,
                );
            });
            ui.add_enabled_ui(d.count_model == COUNT_MULTINOMIAL, |ui| {
                choice(ui, t("models-prior"), &BAYES_TABLE_PRIORS, &mut d.factor);
            });
            let shapes = d.shapes_used();
            wide_field(ui, shapes, t("models-bayes-gamma-shapes"), &mut d.shapes);
            ui.horizontal(|ui| {
                ui.label(t("models-bayes-gamma-scale"));
                small_field(ui, d.count_model == COUNT_POISSON, &mut d.scale);
            });
            let nonparametric = d.count_model == COUNT_NONPARAMETRIC;
            wide_field(
                ui,
                nonparametric,
                t("models-bayes-dirichlet-parameters"),
                &mut d.lambdas,
            );
            ui.weak(t("models-bayes-shapes-hint"));
        });
    });
    egui::CollapsingHeader::new(t("models-bayes-posterior-header")).show(ui, |ui| {
        let on = d.draws_used();
        ui.horizontal(|ui| {
            ui.label(t("models-bayes-draws"));
            small_field(ui, on, &mut d.mc_samples);
            ui.label(t("models-seed-empty-random"));
            small_field(ui, on, &mut d.seed);
        });
    });
    egui::CollapsingHeader::new(t("models-bayes-table")).show(ui, |ui| {
        ui.checkbox(&mut d.suppress_table, t("models-bayes-hide-crosstab"));
        ui.add_enabled_ui(!d.suppress_table, |ui| {
            checkboxes(ui, &BAYES_CELLS, &mut d.cells);
        });
        ui.checkbox(&mut d.chisq, t("models-bayes-chi-square-tests"));
        ui.checkbox(&mut d.lrt, t("models-bayes-likelihood-ratio"));
        ui.checkbox(&mut d.descending, t("models-bayes-categories-descending"));
    });
}
