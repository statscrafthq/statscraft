//! CURVEFIT: eleven curves of one independent variable, or of the case sequence, fitted by
//! least squares on their linear forms.
//!
//! Rules noted from the Command Syntax Reference and the Algorithms manual:
//! - Linear forms: LINEAR y on t; LOGARITHMIC y on ln t; INVERSE y on 1/t; QUADRATIC and CUBIC
//!   y on powers of t; COMPOUND, GROWTH and EXPONENTIAL ln y on t; POWER ln y on ln t; S ln y
//!   on 1/t; LGSTIC ln(1/y - 1/u) on t (1/u = 0 without UPPERBOUND). A model whose forms are
//!   undefined for some case (y or t not above 0 for a logarithm, t = 0 for 1/t) is not fitted.
//! - b0 = exp(constant) for COMPOUND, POWER, EXPONENTIAL and LGSTIC and b1 = exp(slope) for
//!   COMPOUND and LGSTIC, each standard error scaled by the same exp; t tests stay on the
//!   linear form. NOCONSTANT leaves b0 out (0 or 1).
//! - Fit, residual (original units) and the prediction interval
//!   back(yhat* -/+ t s sqrt(1 + h)), h the leverage x'(X'WX)^-1 x with the constant column.
//! - Listwise deletion over all named variables; case weights only with an independent; the
//!   case sequence is 1, 2, ... from the first case of the USE range (of the file without USE).
//! - The fit uses the USE range; fits and forecasts are saved from its first case to the end of
//!   the PREDICT period (to the end of the USE range without PREDICT). Past the file the
//!   sequence goes on; an independent variable has forecasts only where it has values.
//! - QUADRATIC and CUBIC are not fitted when a term's tolerance falls below 0.0001.

use crate::chart::{Axis, ChartKind};
use crate::descriptives::{case_weights, number};
use crate::dist::{t_p, t_quantile};
use crate::npar_tests::text;
use crate::plot::{Plot, Point, PointGroup};
use crate::regression::table;
use crate::wls::{LeastSquares, anova_table, least_squares, numeric_column, summary_table};
use crate::{Cell, Chart, Engine, Error, Table};
use statscraft_data::Measure;
use statscraft_syntax::{CurveModel, Curvefit};

/// A case's fit, residual and lower and upper prediction limits.
type Saved = [Option<f64>; 4];

fn label(model: CurveModel) -> &'static str {
    match model {
        CurveModel::Linear => "Linear",
        CurveModel::Logarithmic => "Logarithmic",
        CurveModel::Inverse => "Inverse",
        CurveModel::Quadratic => "Quadratic",
        CurveModel::Cubic => "Cubic",
        CurveModel::Compound => "Compound",
        CurveModel::Power => "Power",
        CurveModel::S => "S",
        CurveModel::Growth => "Growth",
        CurveModel::Exponential => "Exponential",
        CurveModel::Logistic => "Logistic",
    }
}

/// The predictors of the linear form at t; None where they are undefined.
fn terms(model: CurveModel, t: f64) -> Option<Vec<f64>> {
    match model {
        CurveModel::Logarithmic | CurveModel::Power => (t > 0.0).then(|| vec![t.ln()]),
        CurveModel::Inverse | CurveModel::S => (t != 0.0).then(|| vec![1.0 / t]),
        CurveModel::Quadratic => Some(vec![t, t * t]),
        CurveModel::Cubic => Some(vec![t, t * t, t * t * t]),
        _ => Some(vec![t]),
    }
}

/// The names of the predictors of the linear form.
fn term_names(model: CurveModel, x: &str) -> Vec<String> {
    match model {
        CurveModel::Logarithmic | CurveModel::Power => vec![format!("ln({x})")],
        CurveModel::Inverse | CurveModel::S => vec![format!("1 / {x}")],
        CurveModel::Quadratic => vec![x.to_string(), format!("{x} ** 2")],
        CurveModel::Cubic => vec![x.to_string(), format!("{x} ** 2"), format!("{x} ** 3")],
        _ => vec![x.to_string()],
    }
}

/// Whether the model is fitted on the log scale.
fn logged(model: CurveModel) -> bool {
    model >= CurveModel::Compound
}

/// The dependent of the linear form; None where it is undefined.
fn linear_y(model: CurveModel, y: f64, inv_u: f64) -> Option<f64> {
    match model {
        CurveModel::Logistic => (y > 0.0 && 1.0 / y - inv_u > 0.0).then(|| (1.0 / y - inv_u).ln()),
        m if logged(m) => (y > 0.0).then(|| y.ln()),
        _ => Some(y),
    }
}

/// From the linear form back to the original units.
fn back(model: CurveModel, v: f64, inv_u: f64) -> f64 {
    match model {
        CurveModel::Logistic => 1.0 / (v.exp() + inv_u),
        m if logged(m) => v.exp(),
        _ => v,
    }
}

/// Whether b0, and the slope b1, are reported as the exp of the linear form's coefficient.
fn exp_coefficients(model: CurveModel) -> (bool, bool) {
    use CurveModel::*;
    (
        matches!(model, Compound | Power | Exponential | Logistic),
        matches!(model, Compound | Logistic),
    )
}

/// The estimate of a model of the dependent in this place of the list, kept for APPLY FIT.
#[derive(Clone)]
pub(crate) struct Stored {
    dependent: usize,
    model: CurveModel,
    ls: LeastSquares,
}

/// Values shown in both parameter tables, separate from the fit used for tests and predictions.
#[derive(Clone, Copy)]
struct Estimate {
    b: Option<f64>,
    se: Option<f64>,
}

fn exp_estimate(b: f64, se: f64) -> (Estimate, Vec<String>) {
    if !b.is_finite() {
        return (Estimate { b: None, se: None }, Vec::new());
    }

    let mut losses = Vec::new();
    let mut positive = |value: f64, name: &str| {
        if value == 0.0 {
            losses.push(format!("{name} underflow"));
            None
        } else if value.is_infinite() {
            losses.push(format!("{name} overflow"));
            None
        } else {
            Some(value)
        }
    };
    let e = b.exp();
    let estimate = positive(e, "estimate");
    let error = if se == 0.0 {
        Some(0.0)
    } else if se.is_finite() && se > 0.0 {
        // A rounded subnormal, zero or infinite multiplier can hide a valid product.
        let scaled = if e.is_normal() {
            e * se
        } else {
            (b + se.ln()).exp()
        };
        positive(scaled, "standard error")
    } else {
        None
    };
    (
        Estimate {
            b: estimate,
            se: error,
        },
        losses,
    )
}

/// A fitted model of one dependent.
struct Fitted {
    model: CurveModel,
    ls: LeastSquares,
    constant: Option<Estimate>,
    slopes: Vec<Estimate>,
}

impl Fitted {
    fn new(
        model: CurveModel,
        ls: LeastSquares,
        dependent: &str,
        warnings: &mut Vec<String>,
    ) -> Self {
        let mut report = |term: &str, b: f64, se: f64, exponentiate: bool| {
            if !exponentiate {
                return Estimate {
                    b: Some(b),
                    se: Some(se),
                };
            }
            let (estimate, losses) = exp_estimate(b, se);
            if !losses.is_empty() {
                warnings.push(format!(
                    "CURVEFIT detected {} for the {term} of the {} model of {dependent} (log value {b:?}). Affected cells are empty.",
                    losses.join(" and "), label(model)
                ));
            }
            estimate
        };
        let (exp_b0, exp_b1) = exp_coefficients(model);
        let constant = ls
            .constant
            .then(|| report("constant", ls.intercept, ls.intercept_se(), exp_b0));
        let slopes = ls
            .slopes
            .iter()
            .enumerate()
            .map(|(a, &b)| report("b1", b, ls.slope_se(a), exp_b1))
            .collect();
        Self {
            model,
            ls,
            constant,
            slopes,
        }
    }

    /// The fit and the prediction interval at t, in the original units.
    fn predict(&self, t: f64, inv_u: f64, t_crit: f64) -> Option<(f64, f64, f64)> {
        let x = terms(self.model, t)?;
        let (v, h) = self.ls.predict(&x);
        let half = t_crit * (self.ls.mse() * (1.0 + h)).sqrt();
        let (a, b) = (
            back(self.model, v - half, inv_u),
            back(self.model, v + half, inv_u),
        );
        Some((back(self.model, v, inv_u), a.min(b), a.max(b)))
    }
}

impl Engine {
    /// The command with APPLY resolved: the previous CURVEFIT's specifications, those this one
    /// gives replacing theirs, and the variables of the previous one when this gives none.
    pub(crate) fn curvefit_spec(&self, command: &Curvefit) -> Result<Curvefit, Error> {
        let Some(apply) = &command.apply else {
            return Ok(command.clone());
        };
        if let Some(model) = apply {
            return Err(Error(format!(
                "CURVEFIT APPLY of the named model '{model}' is not supported; APPLY \
                 without a name uses the previous CURVEFIT"
            )));
        }
        let Some(previous) = &self.ts_models.curvefit else {
            return Err(Error(
                "CURVEFIT APPLY: there is no earlier CURVEFIT to apply".into(),
            ));
        };
        let mut spec = (**previous).clone();
        if !command.dependents.is_empty() {
            spec.dependents.clone_from(&command.dependents);
            spec.independent.clone_from(&command.independent);
        }
        let given = command.given;
        if given.models {
            spec.models.clone_from(&command.models);
        }
        if given.cin {
            spec.cin = command.cin;
        }
        if given.upper_bound {
            spec.upper_bound = command.upper_bound;
        }
        if given.constant {
            spec.constant = command.constant;
        }
        if given.plot {
            spec.plot = command.plot;
        }
        if given.id {
            spec.id.clone_from(&command.id);
        }
        if given.anova {
            spec.anova = command.anova;
        }
        if given.template {
            spec.template = command.template;
        }
        // new variables are saved only when this command says so
        (spec.save_pred, spec.save_resid, spec.save_cin) =
            (command.save_pred, command.save_resid, command.save_cin);
        spec.apply = None;
        spec.apply_fit = command.apply_fit;
        spec.given = Default::default();
        Ok(spec)
    }

    pub(crate) fn curvefit(&mut self, command: &Curvefit) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let shown = self.shown();
        let tset = &self.tset;
        // the smallest tolerance QUADRATIC and CUBIC accept
        let tolerance = tset.toler;
        let include = tset.include;
        let constant = command.constant.unwrap_or(tset.constant);
        let level = command.cin.unwrap_or(tset.cin);
        let saving = command.save_pred || command.save_resid || command.save_cin;
        // without SAVE, TSET NEWVAR decides: all four variables, numbered from 1 (CURRENT) or
        // from the first free number (ALL), or none
        let (wanted, from_one) = match (saving, tset.newvar) {
            (true, _) => (
                [
                    command.save_pred,
                    command.save_resid,
                    command.save_cin,
                    command.save_cin,
                ],
                false,
            ),
            (false, statscraft_syntax::NewVar::None) => ([false; 4], false),
            (false, newvar) => ([true; 4], newvar == statscraft_syntax::NewVar::Current),
        };
        let mxnewvars = tset.mxnewvars as usize;
        // TSET ID labels the points when the command names none and the variable exists
        let id_name = command
            .id
            .clone()
            .or_else(|| tset.id.clone().filter(|id| data.variable(id).is_ok()));
        let dependents = self.expand(&command.dependents)?;
        let ys: Vec<Vec<f64>> = dependents
            .iter()
            .map(|n| numeric_column(data, n, include, "CURVEFIT"))
            .collect::<Result<_, _>>()?;
        let cases = data.case_count();
        // the USE range (first to last) is fitted; values are saved through the PREDICT end
        let (first, last, end) = match cases {
            0 => (0, 0, 0),
            _ => {
                let p = self.periods("CURVEFIT")?;
                (p.first, p.last, p.end.max(p.last))
            }
        };
        let (x, x_text) = match &command.independent {
            Some(name) => (
                numeric_column(data, name, include, "CURVEFIT")?,
                shown.named(data, name),
            ),
            None => (
                (0..cases).map(|k| k as f64 + 1.0 - first as f64).collect(),
                "Sequence".into(),
            ),
        };
        // case weights count only against an independent variable
        let weights = match command.independent {
            Some(_) => case_weights(data)?,
            None => None,
        };
        let id: Option<Vec<String>> = match &id_name {
            Some(name) => {
                let v = data.variable(name)?;
                Some(
                    (0..cases)
                        .map(|k| crate::cluster::value_text(&v, k))
                        .collect(),
                )
            }
            None => None,
        };
        let weight = |k: usize| weights.as_ref().map_or(1.0, |w| w[k]);
        let in_use = match cases {
            0 => 0,
            _ => last + 1 - first,
        };
        let used: Vec<usize> = (first..first + in_use)
            .filter(|&k| weight(k) > 0.0 && !x[k].is_nan() && ys.iter().all(|y| !y[k].is_nan()))
            .collect();
        let models = &command.models;
        let inv_u = match command.upper_bound {
            Some(u) if models.contains(&CurveModel::Logistic) => {
                if let Some(max) = used
                    .iter()
                    .flat_map(|&k| ys.iter().map(move |y| y[k]))
                    .reduce(f64::max)
                    && u <= max
                {
                    return Err(Error(format!(
                        "UPPERBOUND {u} must be above the largest value of the dependent variables, {max}"
                    )));
                }
                1.0 / u
            }
            _ => 0.0,
        };
        let mut warnings = Vec::new();
        if command.apply_fit {
            warnings.push(
                "CURVEFIT APPLY FIT: the tables show the estimates of the original fit; the plot \
                 and the saved variables put them to use on the current data"
                    .to_string(),
            );
        }
        let mut stored: Vec<Stored> = Vec::new();
        if command.template {
            warnings.push("CURVEFIT: TEMPLATE is ignored; charts come as data".to_string());
        }
        let mut tables = vec![table(
            "Case Processing Summary",
            1,
            crate::regression::plain(&["", "N"]),
            vec![
                vec![text("Total Cases"), Cell::Number(in_use as f64)],
                vec![
                    text("Excluded Cases"),
                    Cell::Number((in_use - used.len()) as f64),
                ],
            ],
            Some("A case missing on any variable of the command is left out of every fit.".into()),
        )];
        let mut charts = Vec::new();
        // per dependent and model fitted: its number among all, and the saved values
        let mut saves: Vec<(String, CurveModel, usize, Vec<Saved>)> = Vec::new();
        let c: Vec<f64> = used.iter().map(|&k| weight(k)).collect();
        for (d, dependent) in dependents.iter().enumerate() {
            let y = &ys[d];
            let y_text = shown.named(data, dependent);
            let mut fitted = Vec::new();
            for &model in models {
                if command.apply_fit {
                    let found = (self.ts_models.curve_fits.iter())
                        .find(|s| s.dependent == d && s.model == model);
                    match found {
                        Some(s) => {
                            fitted.push(Fitted::new(model, s.ls.clone(), dependent, &mut warnings))
                        }
                        None => warnings.push(format!(
                            "APPLY FIT: the original CURVEFIT has no {} model for the dependent \
                             variable in place {}; none is shown for {dependent}",
                            label(model),
                            d + 1
                        )),
                    }
                    continue;
                }
                let rows: Option<Vec<(Vec<f64>, f64)>> = used
                    .iter()
                    .map(|&k| Some((terms(model, x[k])?, linear_y(model, y[k], inv_u)?)))
                    .collect();
                let Some(rows) = rows else {
                    warnings.push(format!(
                        "the {} model of {dependent} cannot be fitted: its logarithm or inverse is undefined for some case",
                        label(model)
                    ));
                    continue;
                };
                let (xs, yl): (Vec<Vec<f64>>, Vec<f64>) = rows.into_iter().unzip();
                let g = vec![1.0; xs.len()];
                let ls = least_squares(&xs, &yl, &c, &g, constant);
                // why a fit fails: the dependent (in the model's metric) does not vary, fewer
                // distinct values of the independent than parameters (or no residual degrees of
                // freedom), or terms that depend on each other (a tolerance of 0)
                let flat = yl.iter().all(|v| *v == yl[0]);
                let mut distinct: Vec<f64> = used.iter().map(|&k| x[k]).collect();
                distinct.sort_by(f64::total_cmp);
                distinct.dedup();
                let parameters = xs.first().map_or(0, Vec::len) + usize::from(constant);
                let few = distinct.len() < parameters;
                match ls {
                    Some(ls) if ls.df_res() > 0.0 && ls.tolerance >= tolerance => {
                        stored.push(Stored {
                            dependent: d,
                            model,
                            ls: ls.clone(),
                        });
                        fitted.push(Fitted::new(model, ls, dependent, &mut warnings));
                    }
                    _ if flat => warnings.push(format!(
                        "the {} model of {dependent} cannot be fitted: the dependent does not vary",
                        label(model)
                    )),
                    ref ls if few || ls.as_ref().is_some_and(|ls| ls.df_res() <= 0.0) => {
                        warnings.push(format!(
                            "the {} model of {dependent} cannot be fitted: too few distinct cases",
                            label(model)
                        ))
                    }
                    // terms that depend on each other have a tolerance of 0
                    _ => warnings.push(format!(
                        "the {} model of {dependent} is not fitted: a term's tolerance is below {tolerance}",
                        label(model)
                    )),
                }
            }
            tables.push(estimates_table(
                &fitted,
                &y_text,
                &x_text,
                models,
                command.upper_bound,
            ));
            if command.anova {
                for f in &fitted {
                    let caption = Some(format!(
                        "Dependent variable: {y_text}. {} model.",
                        label(f.model)
                    ));
                    tables.push(summary_table(&f.ls, Vec::new(), caption.clone()));
                    tables.push(anova_table(&f.ls, caption));
                    tables.push(coefficients_table(f, &y_text, &x_text, command.upper_bound));
                }
            }
            if command.plot && !fitted.is_empty() {
                let mut order = used.clone();
                order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
                let point = |k: usize, v: f64, labelled: bool| Point {
                    x: x[k],
                    y: v,
                    z: None,
                    label: labelled
                        .then(|| id.as_ref().map(|id| id[k].clone()))
                        .flatten(),
                };
                let mut groups = vec![PointGroup {
                    name: "Observed".into(),
                    points: order.iter().map(|&k| point(k, y[k], true)).collect(),
                }];
                for f in &fitted {
                    groups.push(PointGroup {
                        name: label(f.model).into(),
                        points: order
                            .iter()
                            .filter_map(|&k| Some(point(k, f.predict(x[k], inv_u, 0.0)?.0, false)))
                            .collect(),
                    });
                }
                let kind = match command.independent {
                    Some(_) => ChartKind::Scatter,
                    None => ChartKind::Line,
                };
                charts.push(Chart::plot(
                    kind,
                    format!("CURVEFIT: {y_text}"),
                    Axis::titled(x_text.clone()),
                    Axis::titled(y_text.clone()),
                    Plot::Points {
                        groups,
                        lines: Vec::new(),
                        z_axis: None,
                        paths: Vec::new(),
                    },
                ));
            }
            if wanted.contains(&true) {
                for f in &fitted {
                    let position = models.iter().position(|m| *m == f.model).expect("listed");
                    let number = d * models.len() + position + 1;
                    let t_crit = t_quantile((1.0 - level / 100.0) / 2.0, f.ls.df_res());
                    let values = (0..cases)
                        .map(|k| {
                            let Some((fit, low, high)) = (k >= first && k <= end && !x[k].is_nan())
                                .then(|| f.predict(x[k], inv_u, t_crit))
                                .flatten()
                            else {
                                return [None; 4];
                            };
                            let finite = |v: f64| v.is_finite().then_some(v);
                            [finite(fit), finite(y[k] - fit), finite(low), finite(high)]
                        })
                        .collect();
                    saves.push((dependent.clone(), f.model, number, values));
                }
            }
        }
        for warning in warnings {
            self.warn(warning);
        }
        if !command.apply_fit {
            self.ts_models.curve_fits = stored;
        }
        self.charts.extend(charts);
        let count = saves.len() * wanted.iter().filter(|w| **w).count();
        if count > mxnewvars && !saves.is_empty() {
            self.warn(format!(
                "CURVEFIT would make {count} new variables, more than TSET MXNEWVARS={mxnewvars}; none are saved"
            ));
        } else if !saves.is_empty() {
            self.all_or_nothing(|engine| {
                let mut last = None;
                let data = engine.active_mut()?;
                for (dependent, model, number, values) in &saves {
                    let roots = ["FIT", "ERR", "LCL", "UCL"];
                    let names = |n: usize| roots.map(|root| format!("{root}_{n}"));
                    let n = match from_one {
                        true => *number,
                        false => (1..)
                            .find(|&n| {
                                names(n)
                                    .iter()
                                    .zip(wanted)
                                    .all(|(name, w)| !w || data.variable_index(name).is_none())
                            })
                            .expect("a free number"),
                    };
                    let model = label(*model);
                    let labels = [
                        format!("Fit of {dependent}, {model} model"),
                        format!("Residual of {dependent}, {model} model"),
                        format!("{level}% lower prediction limit of {dependent}, {model} model"),
                        format!("{level}% upper prediction limit of {dependent}, {model} model"),
                    ];
                    for (i, name) in names(n).iter().enumerate().filter(|(i, _)| wanted[*i]) {
                        data.set_numeric_values(name, values.iter().map(|v| v[i]).collect())?;
                        data.set_variable_label(name, Some(&labels[i]))?;
                        data.set_format(name, "F11.5")?;
                        data.set_measure(name, Measure::Scale)?;
                        if name.starts_with("ERR_") {
                            last = Some((name.clone(), Some(dependent.clone())));
                        }
                    }
                }
                engine.last_error = last.or(engine.last_error.take());
                Ok(())
            })?;
        }
        Ok(tables)
    }
}

/// R square, F test and the estimates of every fitted model of one dependent.
fn estimates_table(
    fitted: &[Fitted],
    y_text: &str,
    x_text: &str,
    models: &[CurveModel],
    upper: Option<f64>,
) -> Table {
    let logistic = models.contains(&CurveModel::Logistic);
    let rows = fitted
        .iter()
        .map(|f| {
            let (fv, sig) = f.ls.f();
            let mut row = vec![
                text(label(f.model)),
                number(Some(f.ls.r_square())),
                number(Some(fv)),
                Cell::Number(f.ls.df_reg()),
                Cell::Number(f.ls.df_res()),
                number(Some(sig)),
                number(f.constant.and_then(|c| c.b)),
            ];
            row.extend((0..3).map(|a| number(f.slopes.get(a).and_then(|c| c.b))));
            if logistic {
                row.push(match f.model {
                    CurveModel::Logistic => number(upper),
                    _ => Cell::Empty,
                });
            }
            row
        })
        .collect();
    let group = |g: &str, names: &[&str]| -> Vec<(String, String)> {
        names
            .iter()
            .map(|n| (g.to_string(), n.to_string()))
            .collect()
    };
    let mut columns = vec![(String::new(), "Equation".to_string())];
    columns.extend(group(
        "Model Summary",
        &["R Square", "F", "df1", "df2", "Sig."],
    ));
    columns.extend(group(
        "Parameter Estimates",
        &["Constant", "b1", "b2", "b3"],
    ));
    if logistic {
        columns.extend(group("Parameter Estimates", &["Upper Bound"]));
    }
    let independent = match x_text {
        "Sequence" => "the case sequence".to_string(),
        x => x.to_string(),
    };
    table(
        "Model Summary and Parameter Estimates",
        1,
        columns,
        rows,
        Some(format!(
            "Dependent variable: {y_text}. The independent variable is {independent}."
        )),
    )
}

/// The coefficients of one model, back on the scale of its equation, constant last.
fn coefficients_table(f: &Fitted, y_text: &str, x_text: &str, upper: Option<f64>) -> Table {
    let df = f.ls.df_res();
    let mut rows: Vec<Vec<Cell>> = term_names(f.model, x_text)
        .into_iter()
        .enumerate()
        .map(|(a, name)| {
            let Estimate { b, se } = f.slopes[a];
            let t = f.ls.slopes[a] / f.ls.slope_se(a);
            vec![
                text(name),
                number(b),
                number(se),
                number(Some(f.ls.beta(a).0)),
                number(Some(t)),
                number(Some(t_p(t, df))),
            ]
        })
        .collect();
    if let Some(Estimate { b, se }) = f.constant {
        let t = f.ls.intercept / f.ls.intercept_se();
        rows.push(vec![
            text("(Constant)"),
            number(b),
            number(se),
            Cell::Empty,
            number(Some(t)),
            number(Some(t_p(t, df))),
        ]);
    }
    let columns = vec![
        (String::new(), String::new()),
        ("Unstandardized Coefficients".into(), "B".into()),
        ("Unstandardized Coefficients".into(), "Std. Error".into()),
        ("Standardized Coefficients".into(), "Beta".into()),
        (String::new(), "t".into()),
        (String::new(), "Sig.".into()),
    ];
    let form = match (f.model, upper) {
        (CurveModel::Logistic, Some(u)) => {
            format!(" The dependent variable is ln(1 / {y_text} - 1 / {u}).")
        }
        (CurveModel::Logistic, None) => format!(" The dependent variable is ln(1 / {y_text})."),
        (m, _) if logged(m) => format!(" The dependent variable is ln({y_text})."),
        _ => String::new(),
    };
    table(
        "Coefficients",
        1,
        columns,
        rows,
        Some(format!("{} model of {y_text}.{form}", label(f.model))),
    )
}

#[cfg(test)]
mod tests {
    /// A growth-type model of an x near 1E-150 has a slope of 1E150 on the log scale, whose
    /// exponential is beyond the largest number: the cell is empty, not infinity.
    #[test]
    fn a_coefficient_beyond_the_largest_number_is_an_empty_cell() {
        let source = "DATA LIST FREE /x y.\nBEGIN DATA\n1.5 4.5\n2.5 6.1\n3.1 5.2\n4.7 7.7\n5.2 9.1\n6.6 9.4\n7.1 12.2\n8.3 12.0\nEND DATA.\n\
                      COMPUTE x = x * 1E-150.\nCURVEFIT y WITH x /MODEL=COMPOUND /PRINT=ANOVA.\nCURVEFIT y WITH x /MODEL=ALL.";
        let result = crate::session::Session::default()
            .run(source, None)
            .unwrap();
        let (mut empty_slopes, mut numbers) = (0, 0);
        for command in &result.commands {
            for t in &command.tables {
                for row in &t.rows {
                    for cell in row {
                        if let crate::Cell::Number(n) = cell {
                            assert!(n.is_finite(), "{}: {row:?}", t.title);
                            numbers += 1;
                        }
                    }
                }
                if t.title == "Model Summary and Parameter Estimates" {
                    let b1 = t.columns.iter().position(|c| c == "b1").unwrap();
                    empty_slopes += t
                        .rows
                        .iter()
                        .filter(|r| matches!(r[b1], crate::Cell::Empty))
                        .count();
                }
            }
        }
        assert!(empty_slopes > 0);
        assert!(numbers > 0, "no number in any table");
    }
}
