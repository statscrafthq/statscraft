//! Drawing of the Ordinal Regression, Multinomial Logistic Regression, Linear Mixed Models and
//! complex samples dialogs, and the editors of terms, means and tests they share with the
//! Generalized Linear Models dialog.

use crate::advanced_dialogs::{
    Advanced, ContrastTest, LinearMixed, MIXED_COMPARISONS, MIXED_DF_METHODS, MIXED_PRINT,
    MIXED_SAVE, MeansTable, Multinomial, NOMREG_BASES, NOMREG_MODELS, NOMREG_PRINT,
    NOMREG_STEP_METHODS, NOMREG_STEP_RULES, Ordinal, PLUM_LINKS, PLUM_PRINT, PROBABILITY_SAVE,
    RANDOM_COVARIANCES, REPEATED_COVARIANCES, SAMPLE_RESIDUALS, SAMPLE_STATISTICS, SAMPLE_TESTS,
    STAGE_ESTIMATORS, STAGE_RATES, SampleDescriptives, SampleOptions, SamplePlan, SampleTables,
    Stage, Terms,
};
use crate::advanced_dialogs::{
    forget_old_covariates, forget_old_factors, kronecker, mixed_print, spatial,
};
use crate::app::{checkboxes, choice, field, file_dialog, target_list, target_one};
use crate::i18n::{t, t_args};
use crate::model_dialogs::GLM_ADJUSTMENTS;
use crate::model_dialogs_view::name_checkboxes;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, TextEdit, Ui};
use statscraft_data::Dataset;
use std::path::{Path, PathBuf};

pub fn body(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut Advanced,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    match d {
        Advanced::Ordinal(d) => ordinal(ui, d, picked),
        Advanced::Multinomial(d) => multinomial(ui, d, picked),
        Advanced::Mixed(d) => mixed(ui, d, picked),
        Advanced::Genlin(d) => crate::genlin_dialog_view::genlin(ui, d, picked),
        Advanced::Glmm(d) => crate::glmm_dialog_view::glmm(ui, d, picked),
        Advanced::Plan(d) => plan(ui, d, picked, folder),
        Advanced::Sampling(d) => crate::cs_sample_dialog_view::sampling_plan(ui, d, picked, folder),
        Advanced::Selection(d) => crate::cs_sample_dialog_view::select_sample(ui, d, folder),
        Advanced::Descriptives(d) => sample_descriptives(ui, d, picked, folder),
        Advanced::Tables(d) => sample_tables(ui, d, picked, folder),
        Advanced::Model(d) => crate::cs_model_dialog_view::sample_model(ui, d, picked, folder),
        Advanced::Correspondence(d) => {
            crate::correspondence_dialog_view::correspondence(ui, data, d, picked)
        }
        Advanced::Mca(d) => crate::mca_dialog_view::mca(ui, d, picked, folder),
        Advanced::Catpca(d) => crate::catpca_dialog_view::catpca(ui, d, picked, folder),
        Advanced::Homals(d) | Advanced::Princals(d) | Advanced::Overals(d) => {
            crate::legacy_scaling_dialog_view::legacy_scaling(ui, data, d, picked)
        }
        Advanced::Anacor(d) => crate::legacy_scaling_dialog_view::anacor(ui, data, d, picked),
        Advanced::Km(d) => crate::survival_dialog_view::kaplan_meier(ui, d, picked),
        Advanced::LifeTables(d) => crate::survival_dialog_view::life_tables(ui, data, d, picked),
        Advanced::Distances(d) => crate::proximities_dialog_view::distances(ui, d, picked, folder),
        Advanced::Proxscal(d) => crate::mds_dialog_view::proxscal(ui, data, d, picked, folder),
        Advanced::Alscal(d) => crate::mds_dialog_view::alscal(ui, d, picked, folder),
        Advanced::Cox(d) => crate::cox_dialog_view::cox(ui, data, d, picked),
        Advanced::Mva(d) => crate::mva_dialog_view::mva(ui, d, picked, folder),
        Advanced::Imputation(d) => crate::imputation_dialog_view::imputation(ui, d, picked, folder),
        Advanced::Summarize(d) => crate::reports_dialog_view::summarize(ui, d, picked),
        Advanced::Codebook(d) => crate::reports_dialog_view::codebook(ui, d, picked),
        Advanced::Olap(d) => crate::reports_dialog_view::olap_cubes(ui, d, picked),
        Advanced::Proportions(d) => crate::proportions_dialog_view::proportions(ui, d, picked),
        Advanced::Hiloglinear(d) => {
            crate::loglinear_dialog_view::model_selection(ui, data, d, picked)
        }
        Advanced::Genlog(d) => crate::loglinear_dialog_view::general_loglinear(ui, d, picked),
        Advanced::WeightedKappa(d) => crate::agreement_dialog_view::weighted_kappa(ui, d, picked),
        Advanced::Fleiss(d) => crate::agreement_dialog_view::fleiss_kappa(ui, d, picked),
        Advanced::Ratio(d) => crate::agreement_dialog_view::ratio(ui, d, picked, folder),
        Advanced::Curve(d) => crate::regression_more_dialog_view::curve_estimation(ui, d, picked),
        Advanced::Probit(d) => crate::regression_more_dialog_view::probit(ui, data, d, picked),
        Advanced::Wls(d) => crate::regression_more_dialog_view::weight_estimation(ui, d, picked),
        Advanced::Manova(d) => crate::multivar_dialog_view::manova(ui, data, d, picked),
        Advanced::Pls(d) => crate::multivar_dialog_view::pls(ui, d, picked),
        Advanced::Knn(d) => crate::multivar_dialog_view::knn(ui, d, picked),
        Advanced::NaiveBayes(d) => crate::naivebayes_dialog_view::naive_bayes(ui, d, picked),
        Advanced::Prefscal(d) => crate::mds_dialog_view::prefscal(ui, d, picked, folder),
        Advanced::Oms(d) => crate::oms_dialog_view::oms(ui, d),
        Advanced::Omsend(d) => crate::oms_dialog_view::omsend(ui, d),
        Advanced::Power(d) => crate::power_dialog_view::power(ui, d),
        Advanced::Nptests(d) => crate::nptests_dialog_view::nptests(ui, d, picked),
        Advanced::Bayes(d) => crate::bayes_dialog_view::bayes(ui, d, picked),
        Advanced::TimeSeries(d) => crate::timeseries_dialog_view::body(ui, data, d, picked),
        Advanced::Validate(d) => crate::data_tools_dialog_view::validate(ui, d, picked),
        Advanced::Compare(d) => crate::data_tools_dialog_view::compare(ui, d, picked, folder),
        Advanced::CopyDictionary(d) => {
            crate::data_tools_dialog_view::apply_dictionary(ui, d, picked, folder)
        }
        Advanced::Conjoint(d) => crate::conjoint_dialog_view::body(ui, data, d, picked, folder),
        Advanced::Simulation(d) => crate::simulation_dialog_view::body(ui, d, folder),
    }
}

/// Checkboxes of the model's variables, Main effects and Interaction to make terms of the
/// checked ones, and the terms, each removed by a click.
pub(crate) fn terms_editor(ui: &mut Ui, id: &str, model: &[String], terms: &mut Terms) {
    ui.push_id(id, |ui| {
        name_checkboxes(ui, model, &mut terms.building);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !terms.building.is_empty(),
                    egui::Button::new(t("models-main-effects")),
                )
                .clicked()
            {
                terms.add(model, false);
            }
            if ui
                .add_enabled(
                    terms.building.len() >= 2,
                    egui::Button::new(t("models-adv-interaction")),
                )
                .clicked()
            {
                terms.add(model, true);
            }
        });
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(260.0);
            if terms.terms.is_empty() {
                ui.weak(t("models-adv-empty"));
            }
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, term) in terms.terms.iter().enumerate() {
                    if ui
                        .button(format!("{}  \u{d7}", term.join("*")))
                        .on_hover_text(t("models-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                terms.terms.remove(i);
            }
        });
    });
}

/// Tables of estimated marginal means, each of crossed factors (none for the overall mean) with
/// an optional comparison of one factor's levels, and the values the covariates are held at.
pub(crate) fn means_editor(
    ui: &mut Ui,
    factors: &[String],
    covariates: &[String],
    tables: &mut Vec<MeansTable>,
    at: &mut Vec<(String, String)>,
    comparisons: &[(&str, &str)],
    adjustments: &[(&str, &str)],
) {
    let mut remove = None;
    for (i, table) in tables.iter_mut().enumerate() {
        ui.push_id(("means", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-adv-table-n", &[("n", (i + 1).into())]));
                if table.factors.is_empty() {
                    ui.weak(t("models-adv-overall-mean"));
                }
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            name_checkboxes(ui, factors, &mut table.factors);
            if !table.factors.contains(&table.compare) {
                table.compare.clear();
            }
            ui.horizontal(|ui| {
                ui.label(t("models-adv-compare-levels"));
                let shown = match table.compare.as_str() {
                    "" => t("models-adv-no-factor").to_string(),
                    c => c.to_string(),
                };
                ComboBox::new("compare", "")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut table.compare,
                            String::new(),
                            t("models-adv-no-factor"),
                        );
                        for f in factors.iter().filter(|f| table.factors.contains(f)) {
                            ui.selectable_value(&mut table.compare, f.clone(), f.as_str());
                        }
                    });
            });
            ui.add_enabled_ui(!table.compare.is_empty(), |ui| {
                choice(
                    ui,
                    t("models-adv-comparison"),
                    comparisons,
                    &mut table.contrast,
                );
                // none where the command adjusts every test alike
                if !adjustments.is_empty() {
                    choice(
                        ui,
                        t("models-adv-adjustment"),
                        adjustments,
                        &mut table.adjustment,
                    );
                }
            });
        });
    }
    if let Some(i) = remove {
        tables.remove(i);
    }
    if ui.small_button(t("models-adv-add-table")).clicked() {
        tables.push(MeansTable::default());
    }
    if !covariates.is_empty() {
        ui.label(t("models-adv-covariates-held"));
        for c in covariates {
            let i = match at.iter().position(|(n, _)| n == c) {
                Some(i) => i,
                None => {
                    at.push((c.clone(), String::new()));
                    at.len() - 1
                }
            };
            ui.push_id(("at", c), |ui| field(ui, c, &mut at[i].1, 60.0));
        }
    }
}

/// Custom tests, each a label and rows of coefficients typed one row per line.
pub(crate) fn tests_editor(ui: &mut Ui, tests: &mut Vec<ContrastTest>) {
    ui.weak(t("models-adv-tests-hint"));
    let mut remove = None;
    for (i, test) in tests.iter_mut().enumerate() {
        ui.push_id(("test", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-adv-test-n", &[("n", (i + 1).into())]));
                ui.label(t("models-label"));
                ui.add(TextEdit::singleline(&mut test.label).desired_width(160.0));
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            ui.add(
                TextEdit::multiline(&mut test.rows)
                    .desired_rows(2)
                    .desired_width(320.0)
                    .font(egui::TextStyle::Monospace),
            );
        });
    }
    if let Some(i) = remove {
        tests.remove(i);
    }
    if ui.small_button(t("models-adv-add-test")).clicked() {
        tests.push(ContrastTest::default());
    }
}

/// The confidence level, maximum iterations and maximum step-halving.
fn iteration_fields(
    ui: &mut Ui,
    ci_level: &mut String,
    iterations: &mut String,
    halvings: &mut String,
) {
    field(ui, t("models-confidence-interval-percent"), ci_level, 50.0);
    field(ui, t("models-maximum-iterations"), iterations, 50.0);
    field(ui, t("models-adv-step-halving"), halvings, 50.0);
}

fn ordinal(ui: &mut Ui, d: &mut Ordinal, picked: &mut Vec<String>) {
    target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    target_list(ui, t("models-covariates"), &mut d.covariates, picked);
    choice(ui, t("models-adv-link"), &PLUM_LINKS, &mut d.link);
    ui.add_space(6.0);
    let model = d.model();
    egui::CollapsingHeader::new(t("models-adv-location")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.custom_location, false, t("models-main-effects"));
            ui.radio_value(&mut d.custom_location, true, t("models-custom"));
        });
        ui.add_enabled_ui(d.custom_location, |ui| {
            terms_editor(ui, "location", &model, &mut d.location);
        });
    });
    egui::CollapsingHeader::new(t("models-scale")).show(ui, |ui| {
        ui.checkbox(&mut d.scale, t("models-adv-scale-terms"));
        ui.add_enabled_ui(d.scale, |ui| {
            terms_editor(ui, "scale", &model, &mut d.scale_terms);
        });
    });
    egui::CollapsingHeader::new(t("models-output")).show(ui, |ui| {
        checkboxes(ui, &PLUM_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        checkboxes(ui, &PROBABILITY_SAVE, &mut d.save);
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        iteration_fields(ui, &mut d.ci_level, &mut d.iterations, &mut d.halvings);
        field(ui, t("models-adv-delta-label"), &mut d.delta, 50.0);
        ui.checkbox(&mut d.include, t("models-user-missing-valid"));
    });
    egui::CollapsingHeader::new(t("models-tests")).show(ui, |ui| {
        ui.weak(t("models-adv-thresholds-hint"));
        tests_editor(ui, &mut d.tests);
    });
    d.bootstrap.view(ui, picked);
}

fn multinomial(ui: &mut Ui, d: &mut Multinomial, picked: &mut Vec<String>) {
    target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
    ui.horizontal(|ui| {
        ui.label(t("models-reference-category"));
        for (i, label) in NOMREG_BASES.iter().enumerate() {
            ui.radio_value(&mut d.base, i, t(label));
        }
        small_field(ui, d.base == 2, &mut d.base_value);
    });
    ui.horizontal(|ui| {
        ui.label(t("models-adv-category-order"));
        ui.radio_value(&mut d.descending, false, t("models-ascending"));
        ui.radio_value(&mut d.descending, true, t("models-descending"));
    });
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    target_list(ui, t("models-covariates"), &mut d.covariates, picked);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-model")).show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, label) in NOMREG_MODELS.iter().enumerate() {
                ui.radio_value(&mut d.model, i, t(label));
            }
        });
        ui.add_enabled_ui(d.model == 2, |ui| {
            let model = d.model_variables();
            terms_editor(ui, "model", &model, &mut d.terms);
            ui.add_space(4.0);
            ui.label(t("models-adv-stepwise-hint"));
            choice(
                ui,
                t("models-method"),
                &NOMREG_STEP_METHODS,
                &mut d.step_method,
            );
            terms_editor(ui, "stepwise", &model, &mut d.step_terms);
        });
        ui.checkbox(&mut d.intercept, t("models-adv-intercept-in-model"));
    });
    egui::CollapsingHeader::new(t("models-adv-stepping")).show(ui, |ui| {
        ui.add_enabled_ui(d.model == 2 && !d.step_terms.terms.is_empty(), |ui| {
            choice(
                ui,
                t("models-adv-hierarchy-rule"),
                &NOMREG_STEP_RULES,
                &mut d.step_rule,
            );
            // only what the chosen method uses
            let [least, most, entry, removal] = d.stepping_fields();
            ui.add_enabled_ui(least, |ui| {
                field(ui, t("models-adv-least-effects"), &mut d.min_effects, 50.0);
            });
            ui.add_enabled_ui(most, |ui| {
                field(ui, t("models-adv-most-effects"), &mut d.max_effects, 50.0);
            });
            ui.add_enabled_ui(entry, |ui| {
                field(ui, t("models-adv-entry-probability"), &mut d.entry, 50.0);
                ui.horizontal(|ui| {
                    ui.label(t("models-adv-entry-test"));
                    ui.radio_value(&mut d.score_entry, false, t("models-adv-likelihood-ratio"));
                    ui.radio_value(&mut d.score_entry, true, t("models-adv-score"));
                });
            });
            ui.add_enabled_ui(removal, |ui| {
                field(
                    ui,
                    t("models-adv-removal-probability"),
                    &mut d.removal,
                    50.0,
                );
                ui.horizontal(|ui| {
                    ui.label(t("models-adv-removal-test"));
                    ui.radio_value(&mut d.wald_removal, false, t("models-adv-likelihood-ratio"));
                    ui.radio_value(&mut d.wald_removal, true, t("models-adv-wald"));
                });
            });
        });
    });
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        checkboxes(ui, &NOMREG_PRINT, &mut d.print);
        ui.horizontal(|ui| {
            ui.label(t("models-adv-history-every"));
            small_field(ui, d.print[14], &mut d.history);
        });
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        checkboxes(ui, &PROBABILITY_SAVE, &mut d.save);
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        iteration_fields(ui, &mut d.ci_level, &mut d.iterations, &mut d.halvings);
        ui.checkbox(&mut d.include, t("models-user-missing-valid"));
    });
    d.bootstrap.view(ui, picked);
}

fn mixed(ui: &mut Ui, d: &mut LinearMixed, picked: &mut Vec<String>) {
    target_list(ui, t("models-subjects"), &mut d.subjects, picked);
    d.forget_old_subjects();
    target_list(ui, t("models-adv-repeated"), &mut d.repeated, picked);
    ui.add_enabled_ui(!d.repeated.is_empty(), |ui| {
        choice(
            ui,
            t("models-adv-repeated-covariance"),
            &REPEATED_COVARIANCES,
            &mut d.repeated_covariance,
        );
        if spatial(REPEATED_COVARIANCES[d.repeated_covariance].0) {
            target_list(ui, t("models-adv-coordinates"), &mut d.coordinates, picked);
        }
        if kronecker(REPEATED_COVARIANCES[d.repeated_covariance].0) {
            target_list(ui, t("models-adv-kronecker"), &mut d.kronecker, picked);
        }
    });
    ui.add_space(6.0);
    target_one(ui, t("models-dependent-variable"), &mut d.dependent, picked);
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    forget_old_factors(&d.factors, &mut d.means);
    target_list(ui, t("models-covariates"), &mut d.covariates, picked);
    forget_old_covariates(&d.covariates, &mut d.means_at);
    ui.add_space(6.0);
    let model = d.model();
    egui::CollapsingHeader::new(t("models-adv-fixed")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.custom_fixed, false, t("models-main-effects"));
            ui.radio_value(&mut d.custom_fixed, true, t("models-custom"));
        });
        ui.add_enabled_ui(d.custom_fixed, |ui| {
            terms_editor(ui, "fixed", &model, &mut d.fixed);
        });
        ui.checkbox(&mut d.intercept, t("models-include-intercept"));
        ui.horizontal(|ui| {
            ui.label(t("models-adv-sum-of-squares"));
            ui.radio_value(&mut d.type_one, false, t("models-adv-type-three"));
            ui.radio_value(&mut d.type_one, true, t("models-adv-type-one"));
        });
    });
    egui::CollapsingHeader::new(t("models-adv-random")).show(ui, |ui| {
        ui.checkbox(&mut d.random, t("models-adv-random-effects-label"));
        ui.add_enabled_ui(d.random, |ui| {
            choice(
                ui,
                t("models-adv-covariance-type"),
                &RANDOM_COVARIANCES,
                &mut d.random_covariance,
            );
            ui.checkbox(&mut d.random_intercept, t("models-include-intercept"));
            terms_editor(ui, "random", &model, &mut d.random_terms);
            ui.label(t("models-adv-subject-combination"));
            if d.subjects.is_empty() {
                ui.weak(t("models-adv-no-subjects"));
            }
            ui.push_id("random subjects", |ui| {
                name_checkboxes(ui, &d.subjects, &mut d.random_subjects);
            });
            ui.checkbox(&mut d.random_solution, t("models-adv-random-solution"));
        });
    });
    egui::CollapsingHeader::new(t("models-estimation")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(t("models-method"));
            ui.radio_value(&mut d.ml, false, t("models-adv-reml"));
            ui.radio_value(&mut d.ml, true, t("models-adv-ml"));
        });
        iteration_fields(ui, &mut d.ci_level, &mut d.iterations, &mut d.halvings);
        ui.horizontal(|ui| {
            ui.label(t("models-adv-degrees-of-freedom"));
            // Kenward-Roger only with REML; the radio shows the method the syntax uses
            let used = d.df_used();
            for (i, (keyword, label)) in MIXED_DF_METHODS.iter().enumerate() {
                let enabled = !(d.ml && *keyword == "KENWARDROGER");
                let radio = egui::RadioButton::new(used == i, t(label));
                if ui.add_enabled(enabled, radio).clicked() {
                    d.df_method = i;
                }
            }
        });
        ui.checkbox(&mut d.include, t("models-user-missing-valid"));
    });
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        checkboxes(ui, &MIXED_PRINT, &mut d.print);
        ui.horizontal(|ui| {
            ui.label(t("models-adv-history-every"));
            small_field(ui, d.print[mixed_print("HISTORY")], &mut d.history);
        });
    });
    egui::CollapsingHeader::new(t("models-adv-em-means")).show(ui, |ui| {
        means_editor(
            ui,
            &d.factors,
            &d.covariates,
            &mut d.means,
            &mut d.means_at,
            &MIXED_COMPARISONS,
            &GLM_ADJUSTMENTS,
        );
    });
    egui::CollapsingHeader::new(t("models-tests")).show(ui, |ui| {
        if d.random {
            ui.weak(t("models-adv-random-rows-hint"));
        }
        tests_editor(ui, &mut d.tests);
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        checkboxes(ui, &MIXED_SAVE, &mut d.save);
    });
}

/// The plan file: a field and Browse, to write a new plan (`save`) or pick one.
pub(crate) fn plan_path(ui: &mut Ui, path: &mut String, save: bool, folder: &mut Option<PathBuf>) {
    ui.horizontal(|ui| {
        ui.strong(t("models-adv-plan-file"));
        if ui.button(t("models-adv-browse")).clicked() {
            let dialog = file_dialog(folder).add_filter(t("models-adv-plan-filter"), &["json"]);
            let chosen = if save {
                dialog.save_file()
            } else {
                dialog.pick_file()
            };
            if let Some(mut chosen) = chosen {
                // the pickers of the other dialogs list .json files only
                if save && chosen.extension().is_none() {
                    chosen.set_extension("json");
                }
                *folder = chosen.parent().map(Path::to_path_buf);
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
    ui.add(TextEdit::singleline(path).desired_width(360.0));
    ui.add_space(6.0);
}

fn plan(ui: &mut Ui, d: &mut SamplePlan, picked: &mut Vec<String>, folder: &mut Option<PathBuf>) {
    plan_path(ui, &mut d.path, true, folder);
    target_one(ui, t("models-adv-sample-weight"), &mut d.weight, picked);
    ui.label(t("models-adv-srs-label"));
    ui.horizontal(|ui| {
        ui.radio_value(
            &mut d.srs_with_replacement,
            false,
            t("models-adv-without-replacement"),
        );
        ui.radio_value(
            &mut d.srs_with_replacement,
            true,
            t("models-adv-with-replacement"),
        );
    });
    let mut remove = None;
    let only = d.stages.len() == 1;
    for (i, stage) in d.stages.iter_mut().enumerate() {
        ui.add_space(6.0);
        ui.push_id(("stage", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-adv-stage-n", &[("n", (i + 1).into())]));
                ui.label(t("models-label"));
                ui.add(TextEdit::singleline(&mut stage.label).desired_width(140.0));
                if ui
                    .add_enabled(!only, egui::Button::new("\u{d7}").small())
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            target_list(ui, t("models-strata"), &mut stage.strata, picked);
            target_list(ui, t("models-adv-clusters"), &mut stage.clusters, picked);
            choice(
                ui,
                t("models-estimation"),
                &STAGE_ESTIMATORS,
                &mut stage.estimator,
            );
            if stage.estimator == 1 {
                choice(ui, t("models-adv-given-by"), &STAGE_RATES, &mut stage.rate);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut stage.rate_by_variable, false, t("models-value"));
                    small_field(ui, !stage.rate_by_variable, &mut stage.rate_value);
                    ui.radio_value(&mut stage.rate_by_variable, true, t("models-variable"));
                });
                ui.add_enabled_ui(stage.rate_by_variable, |ui| {
                    target_one(
                        ui,
                        t("models-adv-read-from"),
                        &mut stage.rate_variable,
                        picked,
                    );
                });
            }
        });
    }
    if let Some(i) = remove {
        d.stages.remove(i);
    }
    if ui
        .add_enabled(
            d.can_add_stage(),
            egui::Button::new(t("models-adv-add-stage")).small(),
        )
        .on_disabled_hover_text(t("models-adv-stages-hint"))
        .clicked()
    {
        d.stages.push(Stage::default());
    }
}

/// Statistics with `more` of the analysis, subpopulations and missing values.
fn sample_options(
    ui: &mut Ui,
    o: &mut SampleOptions,
    picked: &mut Vec<String>,
    more: impl FnOnce(&mut Ui),
) {
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        checkboxes(ui, &SAMPLE_STATISTICS, &mut o.statistics);
        ui.horizontal(|ui| {
            ui.checkbox(&mut o.ci, t("models-adv-ci-level"));
            small_field(ui, o.ci, &mut o.ci_level);
        });
        more(ui);
    });
    egui::CollapsingHeader::new(t("models-adv-subpopulations")).show(ui, |ui| {
        target_list(
            ui,
            t("models-adv-subpopulations"),
            &mut o.subpopulations,
            picked,
        );
        ui.checkbox(&mut o.separate, t("models-adv-separate-subpopulations"));
    });
    egui::CollapsingHeader::new(t("models-adv-missing-values")).show(ui, |ui| {
        ui.checkbox(&mut o.listwise, t("models-adv-listwise"));
        ui.checkbox(&mut o.include, t("models-adv-class-missing"));
    });
}

fn sample_descriptives(
    ui: &mut Ui,
    d: &mut SampleDescriptives,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    plan_path(ui, &mut d.plan, false, folder);
    target_list(ui, t("models-adv-measures"), &mut d.summary, picked);
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.mean, t("models-mean"));
        ui.checkbox(&mut d.sum, t("models-adv-sum"));
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-adv-ratio")).show(ui, |ui| {
        target_list(ui, t("models-adv-numerators"), &mut d.numerators, picked);
        target_list(
            ui,
            t("models-adv-denominators"),
            &mut d.denominators,
            picked,
        );
    });
    let population_size = &mut d.population_size;
    sample_options(ui, &mut d.options, picked, |ui| {
        ui.checkbox(population_size, t("models-population-size"));
    });
}

fn sample_tables(
    ui: &mut Ui,
    d: &mut SampleTables,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    plan_path(ui, &mut d.plan, false, folder);
    if d.crosstabs {
        target_list(ui, t("models-adv-rows"), &mut d.variables, picked);
        target_one(ui, t("models-adv-column"), &mut d.column, picked);
    } else {
        target_list(ui, t("models-variables"), &mut d.variables, picked);
    }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-adv-cells")).show(ui, |ui| {
        let options = d.cell_options();
        checkboxes(ui, options, &mut d.cells[..options.len()]);
    });
    let crosstabs = d.crosstabs;
    let (residuals, cumulative) = (&mut d.residuals, &mut d.cumulative);
    sample_options(ui, &mut d.options, picked, |ui| {
        if !crosstabs {
            ui.checkbox(cumulative, t("models-adv-cumulative"));
            return;
        }
        // left enabled, so a tick can be taken back when the message asks for table percents
        ui.weak(t("models-adv-with-table-percents"));
        checkboxes(ui, &SAMPLE_RESIDUALS, residuals);
    });
    egui::CollapsingHeader::new(t("models-tests")).show(ui, |ui| {
        if d.crosstabs {
            checkboxes(ui, &SAMPLE_TESTS, &mut d.tests);
        } else {
            ui.checkbox(&mut d.homogeneity, t("models-adv-homogeneity"));
        }
    });
}
