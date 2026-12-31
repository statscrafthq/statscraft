# Changelog

<!-- For writers: write for a user. Each release gets one or two plain sentences on what it brings,
then at most five one-line bullets of the main visible changes. No option-by-option lists,
no test or verification notes, no comparisons with other software, no internal history. -->

## 0.76.10 (2026-12-31)

MIXED and GENLINMIXED calculate derivatives more accurately for long ARMA11 series with shared random effects. This also covers several shorter series with more than 2000 affected observations in total.

## 0.76.9 (2026-12-30)

MIXED and GENLINMIXED now calculate derivatives more accurately when random effects link ARMA11 series near a covariance boundary. If the step halving limit is reached, both commands warn that the estimates may still change.

## 0.76.8 (2026-12-30)

GENLINMIXED fits models with separate random effect variances for many groups faster.

## 0.76.7 (2026-12-30)

GENLINMIXED now fits grouped repeated measures faster when random effects link only some of the groups.

## 0.76.6 (2026-12-30)

GENLINMIXED fits repeated measures faster when groups have separate covariance parameters and the model has no random effects.

## 0.76.5 (2026-12-30)

MIXED and GENLINMIXED now check both positive and negative starting correlations for ARMA11 repeated measures. This helps models with negative correlations converge and report standard errors.

## 0.76.4 (2026-12-29)

MIXED and GENLINMIXED fit ARMA11 models faster when one subject has more than 2000 measurements and other series have 33 to 2000 measurements. One-sample t tests also run faster when several variables give the same test statistic and sample size.

## 0.76.3 (2026-12-29)

MIXED and GENLINMIXED now keep long ARMA11 series accurate when the autoregressive parameter is close to either -1 or 1. Long AR1 series also retain small prediction errors at these extremes.

## 0.76.2 (2026-12-29)

GLM and UNIANOVA now keep robust standard errors, Wald tests and saved coefficient correlations accurate when regression weights are very large or very small. Tests against a large reference value also retain small differences that can disappear when the intercept is rounded.

## 0.76.1 (2026-12-29)

GLM, UNIANOVA, MIXED and GENLINMIXED now keep the correct predictors when very large or small weights distort intermediate products. Mixed models also avoid false fit failures and incorrect Pearson residuals, standard errors and correlations between coefficients at these scales.

## 0.76.0 (2026-12-29)

MIXED and GENLINMIXED now allow up to 32 distinct positions off a straight line in subjects with more than 2000 measurements for SP_EXPONENTIAL and SP_POWER. Predictions also retain small contributions from points very close to the line.

## 0.75.0 (2026-12-28)

MIXED and GENLINMIXED now fit SP_EXPONENTIAL and SP_POWER with up to four distinct positions off a straight line per subject, even with more than 2000 measurements. The fit uses the actual distances between positions and allows repeated measurements at the same position.

## 0.74.0 (2026-12-27)

MIXED and GENLINMIXED now fit SP_EXPONENTIAL and SP_POWER when one measurement per subject falls off a straight line, even with more than 2000 measurements. Weighted sums, means and MIXED contrast tests also retain more accurate results across large differences in scale.

## 0.73.2 (2026-12-27)

PREFSCAL runs faster on large tables and warns when it reaches the iteration limit before convergence. The Windows installation guide now explains how to verify the publisher before running the installer.

## 0.73.1 (2026-12-27)

MIXED and GENLINMIXED fit some models with shared random effects faster. GENLINMIXED also skips unnecessary calculations when groups have separate covariance parameters.

## 0.73.0 (2026-12-26)

MIXED and GENLINMIXED now accept several SPCOORDS variables for SP_EXPONENTIAL and SP_POWER when each subject with more than 2000 measurements lies exactly on a straight line. Subjects can follow different lines.

## 0.72.1 (2026-12-26)

MIXED and GENLINMIXED can fit UN_AR1 and UN_CS faster when subjects have different numbers of measurements and at least one has more than 2000.

## 0.72.0 (2026-12-26)

MIXED and GENLINMIXED now fit UN_AR1 with more than 2000 measurements per subject. If a subject misses a wave that others in the same residual group attended, the model keeps that gap when calculating correlations.

## 0.71.0 (2026-12-23)

MIXED and GENLINMIXED can now fit UN_CS with more than 2000 measurements per subject. You can use this model even when some outcomes are missing from individual waves.

## 0.70.0 (2026-12-22)

MIXED and GENLINMIXED can now fit SP_POWER with one coordinate for more than 2000 measurements per subject. Both commands keep very small correlation estimates and standard errors and warn when a result falls outside the numeric range.

* If the starting correlation for a long series rounds to 0 or 1, the message suggests rescaling the coordinate.

## 0.69.0 (2026-12-22)

MIXED and GENLINMIXED can now fit more than 2000 measurements per subject with exponential spatial correlation along one coordinate, even when the spacing is uneven. For exponential, Gaussian and spherical correlations, both commands handle very large or very small gaps and report ranges and confidence intervals in the original units.

* Statscraft now uses [MITNC-1.0](LICENSE). It excludes Anthropic and the other parties listed in Section 2. Copies already distributed under MIT keep their original license.

## 0.68.2 (2026-12-22)

GENLIN now gives more accurate slope estimates and standard errors when a predictor is far from zero in ordinal models or models with repeated measurements. This also fixes spurious convergence warnings in ordinal models.

## 0.68.1 (2026-12-22)

GLM and UNIANOVA now keep standard errors and test results for custom contrasts with very large or very small coefficients. If a result is outside the numeric range, a warning explains why it is blank.

## 0.68.0 (2026-12-21)

You can now add a worksheet to an existing workbook or replace one by name with SAVE TRANSLATE /APPEND. MIXED and GENLINMIXED can fit more than 2000 measurements per subject with AR1, ARMA11 or compound symmetry.

* MANOVA computes joint Roy intervals for terms with more than one degree of freedom.
* DISCRIMINANT warns when the selected cases rule out cross-validation. A TIME PROGRAM that cannot be saved stays available in memory.
* Chart tables and pictures preserve literal backslash-n text in data values.
* OUTPUT EXPORT accepts /REPORT as another spelling of /HTML.
* PROXIMITIES reports how many K1 or SS3 pairs stay at the limit after rescaling.

## 0.67.0 (2026-12-21)

Statscraft now draws local regression curves and interval bands on scatterplots. You can also save fitted models for later use and request exact confidence intervals for Pearson correlations.

* IGRAPH can connect points to a fit and mark reference values on scatterplots, bar charts, line charts and area charts.
* Workbooks include a reference column and an editable dashed line where the chart supports it.
* CORRELATIONS accepts /CI METHOD=EXACT for pairs with a total case weight of at least 3.
* REGRESSION, LOGISTIC REGRESSION and DISCRIMINANT can save fitted models as JSON. BAYES REGRESSION can save parameter estimates and conditional covariance.
* Checking syntax leaves existing model files untouched.

## 0.66.6 (2026-12-17)

GLM and UNIANOVA now preserve small effects even when the residual variation is large. The model sum of squares also keeps small differences between group means.

* Type I and II tests warn when the selected models cannot be compared. Other effects remain available.
* Type II tests without an intercept keep the adjustment for a factor that follows group slopes with a large offset.
* When a partial effect falls outside the fitted model, a warning explains why its automatic contrast and related robust or random effects tests are unavailable. The partial sum of squares stays in the table.
* Automatic contrast tables show enough digits to reuse coefficients in LMATRIX.
* Large predictor offsets have less impact on the accuracy of robust standard errors, custom contrasts and expected mean squares.

## 0.66.5 (2026-12-17)

NOMREG now keeps the common slope and its standard error when a predictor has different large offsets across groups. The fix applies in either term order, with or without an intercept.

## 0.66.4 (2026-12-17)

Statscraft improves multinomial logistic regression when a predictor has a large offset.

* NOMREG keeps estimable group slopes and their standard errors in either term order, including in stepwise fits.
* Models without an intercept can use a full set of group indicators to account for a common offset.
* If removing a term increases the number of fitted parameters, NOMREG warns that the likelihood ratio test is unavailable and continues checking other terms.

## 0.66.3 (2026-12-16)

Statscraft improves estimates and tests for models with large predictor offsets.

* MANOVA keeps estimable continuous terms and interactions in DESIGN. If omitting a term raises the numerical rank, MANOVA explains why the affected tests are unavailable.
* NLR and CNLR give more accurate standard errors and confidence intervals, including for models with active constraints.
* CURVEFIT warns when an estimate or standard error is too large or too small to report after conversion from the log scale. Other results remain available.

## 0.66.2 (2026-12-16)

Statscraft improves tests and estimates for models that combine a group with a predictor far from zero.

* LOGISTIC REGRESSION keeps estimable interactions in either term order and improves joint score tests for very small predictor values.
* MIXED and VARCOMP retain both slopes in a two-group Type I test when the interaction comes before the group.
* GLM and UNIANOVA improve the expected mean squares for the interaction and the group in these models.

## 0.66.1 (2026-12-16)

Statscraft computes more accurate model results when a predictor has a large offset, such as a date measured from a distant starting point.

* GENLIN preserves the slope and standard error of a predictor that could previously appear to have a zero coefficient.
* MANOVA improves estimates, tests and predictions for WITH covariates. It also keeps the contribution of observations with much smaller weights than others in the same group.
* GLM and UNIANOVA improve Type I and II sums of squares when an interaction enters a model before its factor.

## 0.66.0 (2026-12-16)

Statscraft keeps completed tables when a run stops and lists the data files it wrote. A stopped run can save a new workbook with the error on a separate sheet while leaving any existing workbook intact.

* SORT CASES can save the sorted data. If the file write fails, the cases keep their previous order. SAVE can set file permissions.
* PRINT and WRITE share column formats and check that commands writing to the same file agree on the byte order mark. Tables show small nonzero results with more precision.
* GGRAPH can combine chart programs from files and inline text, filter named datasets and summarize multiple response sets.
* Repeated measures GLM can plot standardized residuals and spread against level for each dependent variable.
* TREE finds eligible CRT splits under minimum child sizes and searches up to 32 categories of a nominal predictor for multiclass outcomes.

## 0.65.0 (2026-12-15)

Statscraft can now save each selected output item in a separate file and report how many cases a calculation could not evaluate.

* OMS OUTPUTSET names files by label or table subtype. Requests in one folder keep their own table numbers, and repeated names get numbered suffixes to protect existing files.
* SAVE, SAVE CODEPAGE, SAVE TRANSLATE and EXPORT honor FILTER or USE with UNSELECTED=DELETE. An empty value after the equals sign stops the export.
* SAS transport exports report changed column names and nonzero values rounded to zero.
* Numeric warnings count each case once per operation, even in loops. Unicode string functions drop trailing spaces from variables unless you use NTRIM.
* TREE applies category limits by growth method. CRT and QUEST warn when they fit more classes than the 126 probabilities they can save.

## 0.64.0 (2026-12-15)

This release adds input formats and split-group output, improves numerical accuracy and protects data when reading and writing files.

* FACTOR keeps component scores accurate when variables use very different units. RELIABILITY preserves fit statistics at small scales, and MATRIX resolves small eigenvalues alongside large ones.
* COXREG time programs can use the original case number after filtering and splitting. MANOVA reports weighted predicted means for designs with continuous terms.
* With SPLIT FILE, RATIO STATISTICS writes the groups to one file. TWOSTEP CLUSTER analyzes each group and warns once when it skips model and state files.
* DATA LIST, NUMBER and ALTER TYPE read clocks with spaces, durations, weekdays and months. ALTER TYPE also reads zoned decimals, unsigned hexadecimal values and custom currencies.
* XSAVE rejects duplicate destinations before writing. Long document lines in .sav files split between characters, and opening a code-page file triples text widths up to 32,767 bytes.

## 0.63.1 (2026-12-14)

This release fixes calculations at extreme scales and two cases where commands produced unintended output.

* COMPUTE keeps SD, CFVAR and VARIANCE accurate when squaring the differences would overflow or round them to zero.
* [XSAVE](docs/commands/xsave.md) inside DO REPEAT now raises a syntax error before any files are written, including in nested blocks.
* [MANOVA](docs/commands/manova.md) warns and omits PMEANS tables and plots for designs with MUPLUS. Casewise residuals and results for other designs stay available.

## 0.63.0 (2026-12-10)

An accuracy release: many more procedures give the same results whatever the units or the offset of the data, and a statistic that cannot be computed is left empty with a reason instead of showing 0, a negative value or a misleading test. Labels can now break across lines in tables and charts.

- `\n` in a variable or value label starts a new line in table headers, row labels and chart labels, in the window, Excel, Word, PowerPoint, Markdown and HTML; significance values show three decimals in the output and the Excel export.
- [GLM](docs/commands/glm.md), [LOGISTIC REGRESSION](docs/commands/logistic-regression.md), [GENLOG](docs/commands/genlog.md), [PROBIT](docs/commands/probit.md), [ARIMA](docs/commands/arima.md), [REGRESSION](docs/commands/regression.md), [QUANTILE REGRESSION](docs/commands/quantile-regression.md), [CLUSTER](docs/commands/cluster.md), [PREFSCAL](docs/commands/prefscal.md), [SIMRUN](docs/commands/simrun.md), [MATRIX](docs/commands/matrix.md) and many other procedures give the same results when a variable is in very large or small units or far from 0.
- [ANOVA](docs/commands/anova.md), [MIXED](docs/commands/mixed.md), [CROSSTABS](docs/commands/crosstabs.md), [KM](docs/commands/km.md), [VARCOMP](docs/commands/varcomp.md), [SURVIVAL](docs/commands/survival.md), [PLUM](docs/commands/plum.md), [NOMREG](docs/commands/nomreg.md), [DISCRIMINANT](docs/commands/discriminant.md) and others leave a statistic empty with a warning or note when it cannot be computed, for example with no error degrees of freedom, weights that sum to 1 or less, or separated data.
- New options: [ONEWAY](docs/commands/oneway.md) /ES effect sizes, [CROSSTABS](docs/commands/crosstabs.md) HIDESMALLCOUNTS, column proportion tests (PROP, BPROP), SHOWDIM and partial gammas, [UNIANOVA](docs/commands/unianova.md) POSTHOC WALLER, [MANOVA](docs/commands/manova.md) PLOT=ALL, [CORRELATIONS](docs/commands/correlations.md) /PRINT=NOMATRIX, [EXAMINE](docs/commands/examine.md) with three or more factors, [AGGREGATE](docs/commands/aggregate.md) OVERWRITE=YES, spatial and Kronecker covariance structures and random effects linking more than 2000 cases in [MIXED](docs/commands/mixed.md) and [GENLINMIXED](docs/commands/genlinmixed.md), and [TREE](docs/commands/tree.md), [NOMREG](docs/commands/nomreg.md), [COXREG](docs/commands/coxreg.md) and [GENLIN](docs/commands/genlin.md) model files.
- Stata 4 to 7 files read and write ([GET STATA](docs/commands/get-stata.md), [SAVE TRANSLATE](docs/commands/save-translate.md) /VERSION=4 to 7), a waiting [TIME PROGRAM](docs/commands/time-program.md) stays across runs and in file sessions, [TSMODEL](docs/commands/tsmodel.md) and [TSAPPLY](docs/commands/tsapply.md) point OUTPMML at OUTFILE, an error inside [LOOP](docs/commands/loop.md) names its own line, label and other dictionary commands work inside [DO IF](docs/commands/do-if.md) and LOOP, [CD](docs/commands/cd.md) reads environment variables, and MATRIX files and the .sav writer keep more of what they are given.

## 0.62.0 (2026-12-08)

Variables can now be reordered directly in the data editor, and cut, copy and paste work across both Variable View and Data View with standard keyboard shortcuts and context menus. This release also adds unit-independent results for multiple imputation and Bayesian regression, plus safer handling of undefined standard errors in KM and complex samples.

- Reorder one or more selected variables by dragging row numbers in Variable View or column headers in Data View, or with Move up / Move down, Move left / Move right and Cut / Paste in the context menu.
- Cut, copy and paste with Ctrl+X, Ctrl+C and Ctrl+V (Cmd on macOS) and context menus across both views: copy individual variable attributes or whole rows in Variable View, and copy whole columns with data and dictionary properties in Data View.
- MULTIPLE IMPUTATION (and the pooled model tests of its results), BAYES REGRESSION and the REGRESSION partial plots no longer depend on the units of a predictor: a predictor in millions gives the same imputations, tests and posteriors as the same predictor in units.
- [KM](docs/commands/km.md) leaves the standard error and confidence interval of the mean and median empty for a group of one case (weights summing to 1 or less), with a warning.
- The complex samples commands ([CSTABULATE](docs/commands/cstabulate.md), [CSGLM](docs/commands/csglm.md) and the other models) leave standard errors, intervals and tests empty, with a warning, when the Yates-Grundy variance of an UNEQUAL_WOR design is negative, instead of showing 0 or a zero-width interval; a design with one sampling unit in every stratum warns that no degrees of freedom are left.

## 0.61.0 (2026-12-03)

The first release with signed Windows files: Windows names Kood kolm OÜ as the publisher instead of an unknown one. It also brings unit-independent results for more models and several CTABLES fixes.

- The Windows installer, its uninstaller and both programs in the installer and the .zip are signed by Kood kolm OÜ. An installed earlier version needs no uninstalling: the new installer installs over it.
- LOGISTIC REGRESSION, ARIMA, TSMODEL (ARIMA with regressors), NLR, CNLR and GENLOG (cell covariates) no longer depend on the units of a covariate: a covariate in millions gives the same score tests, estimates and standard errors as the same covariate in units.
- [CTABLES](docs/commands/ctables.md) keeps a TOTALN, or a percentage of it, that is above zero when FORMAT EMPTY blanks the empty cells, shows MEAN.SE and SUM.SE for a cell whose weight is between 1 and 1.5, and takes a category as empty (EMPTY=EXCLUDE) when only cases without weight fall in it.
- [CTABLES](docs/commands/ctables.md) CATEGORIES KEY=LABEL puts values without a label after the labelled ones in both orders, and the chi-square test and the column proportion test leave out a table whose rows and columns are one variable or, with weights, a table without weighted counts or weighted row or column percentages, with the reason in the note.

## 0.60.0 (2026-12-02)

A correctness release for the regression and mixed models: results no longer depend on the units a covariate is measured in, and values that cannot be computed are left empty with a warning instead of showing 0, NaN or a misleading test.

- [GENLIN](docs/commands/genlin.md), [NOMREG](docs/commands/nomreg.md), [PLUM](docs/commands/plum.md), [COXREG](docs/commands/coxreg.md), [MIXED](docs/commands/mixed.md) and the complex samples regressions ([CSLOGISTIC](docs/commands/cslogistic.md) and others) keep every term, standard error and joint test when a covariate is in large or small units, such as amounts in millions, and no longer stop after one iteration.
- [MIXED](docs/commands/mixed.md) and [GENLINMIXED](docs/commands/genlinmixed.md) keep each random-effects covariance matrix valid, and a variance that rests at 0 empties only its own standard error, with a warning that names it; AICC is empty when there are too few cases for it.
- [GENLIN](docs/commands/genlin.md) finds complete and quasi-complete separation from CRITERIA CHECKSEP on, and a Lagrange test or goodness-of-fit df that cannot be computed is empty with a warning.
- [GENLINMIXED](docs/commands/genlinmixed.md) fits a count target that is linear in the predictors, sums COVB=ROBUST over the DATA_STRUCTURE subjects, and takes the target's categories only from the cases the model uses.
- A .sav file with NaN or infinite numbers opens with a warning, and [FREQUENCIES](docs/commands/frequencies.md) and [CODEBOOK](docs/commands/codebook.md) count such values as system-missing; -0 shows as 0 and is the same category as 0.

## 0.59.0 (2026-12-02)

GLM and UNIANOVA give more reliable Type III and IV tests when a covariate overlaps a factor, GLM /RANDOM handles error terms more carefully, and GENLOG now stops with a clear error when all weights are 0.

- [GLM](docs/commands/glm.md) and UNIANOVA keep Type III and IV tests scale-invariant when a covariate is collinear with a factor, and GLM /RANDOM scales its error-term solver for large weights and never places a random effect's own mean square in its error denominator.
- GENLOG stops with an error when every case has a weight of 0, instead of fitting a model to empty cells.

## 0.58.0 (2026-12-02)

Agents get a code mode: one call runs a short JavaScript function that uses the MCP tools, so several steps take one round trip.

- Code mode for agents: the MCP tool run_code and `statscraft code` run a JavaScript function in which every MCP tool is a function, so an agent runs several steps in one call, decides from the results and returns only the numbers it needs. See [Code mode](docs/mcp.md#code-mode).

## 0.57.0 (2026-12-01)

The multiple response sets dialog shows the sets already defined, and data in an OpenStatSpec database can be read with GET DATA and changed in place from the MCP server.

- **Data > Define Multiple Response Sets...** now lists the sets already in the dataset under the form, with their type, label and variables, and lets you load any of them into the form to edit.
- [GET DATA](docs/commands/get-data.md) /TYPE=OPENSTATSPEC reads a dataset of an OpenStatSpec database (SQLite, PostgreSQL, MySQL or MariaDB, Dolt) as the active dataset, from `run`, the window and the MCP server. The password comes from STATSCRAFT_DB_PASSWORD, never from the syntax.
- MCP: apply_plan previews or applies an OpenStatSpec transformation plan in place to a dataset in a database, as `statscraft plan --apply` does, in one transaction with an audit row.
- The [OpenStatSpec](docs/databases.md) driver follows specification v0.6.0 with its Conformance Supplement 0.6.

## 0.56.0 (2026-12-01)

A small release: CROSSTABS gets Monte Carlo and exact significance for more measures, and several procedures say plainly when a request cannot apply.

- [CROSSTABS](docs/commands/crosstabs.md) /METHOD=MC now gives a Monte Carlo significance for gamma, the symmetric lambda and the McNemar-Bowker test, and /METHOD=EXACT an exact one for McNemar-Bowker.
- [FREQUENCIES](docs/commands/frequencies.md), [CODEBOOK](docs/commands/codebook.md), [SUMMARIZE](docs/commands/summarize.md) and [MEANS](docs/commands/means.md) warn, naming the variable, when a string variable is asked for statistics it cannot have.
- [ROC](docs/commands/roc.md) honors only the last of a subcommand given twice, warns about it and about contradicting keywords in one subcommand.
- [SURVIVAL](docs/commands/survival.md) warns when no case is left for a table.

## 0.55.0 (2026-11-30)

A review of the procedures against the manual corrects results and edge cases in regression, factor analysis, crosstabs and the descriptive procedures, and GLM and KNN run faster.

- [REGRESSION](docs/commands/regression.md), [LOGISTIC REGRESSION](docs/commands/logistic-regression.md) and [FACTOR](docs/commands/factor.md) give the right values in perfect fits, under regression weights and with covariance matrices, and step without a hidden limit.
- [CROSSTABS](docs/commands/crosstabs.md), [DESCRIPTIVES](docs/commands/descriptives.md), FREQUENCIES, MEANS and EXAMINE take their subcommands in any order and handle empty rows, large weights and missing values as the manual says; [RELIABILITY](docs/commands/reliability.md) works from the covariance matrix.
- [GLM](docs/commands/glm.md), UNIANOVA and REGRESSION compute about twice as fast on large models, and [KNN](docs/commands/knn.md) with a range of neighbors finds them once.
- A number typed or pasted into a cell may carry thousands marks (1,234,567), and the dialogs offer only the options that apply, such as the post hoc tests for unequal variances with one factor.
- The empty window says how to start, and two updates running at once no longer share a download folder.

## 0.54.0 (2026-11-29)

The Data View takes pasted cells, a fill handle and value filters, the window speaks three more languages, a decimal comma works everywhere, and large files open, read, save and run with far less memory and time.

- The [Data View](docs/window.md#the-data-tab) pastes tab-separated cells (Ctrl+V and the right-click menus), has a fill handle that repeats cells or continues a series, Filter by values... on a column, Change to numeric for a text column of plain numbers, and scrolls when a drag passes its edge.
- The window also speaks [Brazilian Portuguese, German and French](docs/window.md#the-language-of-the-window).
- [SET DECIMAL=COMMA](docs/commands/set.md) shows and takes a decimal comma in the data window, in the tables of every command and their exports, and in DATA LIST, GET DATA, NUMBER, STRING and WRITE.
- Large files take far less memory and time: opening compressed .sav files, reading text with GET DATA, SAVE TRANSLATE, .zsav saving, VARSTOCASES, cell edits, long syntax files, hierarchical CLUSTER (3,000 cases in under a second instead of 24) and KNN (20,000 cases in under half a second instead of 60).
- New: [KEYED DATA LIST](docs/commands/keyed-data-list.md), [VERIFY](docs/commands/verify.md), [GENLIN](docs/commands/genlin.md) Tweedie and ordinal `/REPEATED`, and the Waller-Duncan test in [ONEWAY](docs/commands/oneway.md).

## 0.53.0 (2026-11-26)

The window starts new data and takes new variables and cases where you type them, CATPCA gives bootstrap intervals and confidence ellipses, and SAVE CODEPAGE writes data files in a code page.

- File > New > Data opens an empty data window. A name typed in the empty row under the last variable of the Variables tab makes a new numeric variable, and a value typed in the empty row under the last case of the Data tab adds a case ([ADD CASE](docs/commands/add-case.md), a Statscraft extension). NUMERIC and STRING after NEW FILE start the blank dataset.
- [CATPCA](docs/commands/catpca.md) `/RESAMPLE=BOOTSTRAP` analyses balanced or unbalanced bootstrap samples of the cases, turned to the data's solution by a Procrustes rotation, with percentile intervals for the eigenvalues, loadings and category values, interval bands on the transformation plots and, for two dimensions, confidence ellipses (`LDELLAREA`, `OBELLAREA`, `CTELLAREA`, `NELLPNT`); `/SAVE` saves the ellipse areas and `/OUTFILE` takes `ELLCOORD` for their coordinates.
- [SAVE CODEPAGE](docs/commands/save-codepage.md) writes a data file whose text (names, labels, string values, notes) is in a code page of your choice, such as `'1252'` or `'windows-1257'`, with `KEEP`, `DROP` and `UNSELECTED`.
- [ALSCAL](docs/commands/alscal.md) `/FILE` takes `(FIXED)` after CONFIG, ROWCONF, COLCONF, SUBJWGHT and STIMWGHT: those coordinates and weights stay as the file gives them and the rest is solved for them.

## 0.52.0 (2026-11-26)

ALSCAL scales asymmetric and rectangular data with all its models, PLS saves its datasets under SPLIT FILE, and TWOSTEP CLUSTER updates a saved model.

- [ALSCAL](docs/commands/alscal.md) takes `/SHAPE=ASYMMETRIC` and `RECTANGULAR` (unfolding, with `/INPUT=ROWS(n)`), `/CONDITION=ROW`, and the models `ASCAL`, `AINDS` (stimulus weights) and `GEMSCAL` (a metric of its own for every matrix, with `/CRITERIA=DIRECTIONS(q)`).
- [PLS](docs/commands/pls.md) `/OUTDATASET` works under SPLIT FILE: every group is fitted and the CASES, LATENTFACTORS and PREDICTORS datasets hold the groups one after the other, the split variables in front.
- [TWOSTEP CLUSTER](docs/commands/twostep-cluster.md) `/INFILE` updates a model saved with `/OUTFILE STATE`: the saved subclusters and the cases of the active file go into the tree together, with the saved distance, standardization and limits.

## 0.51.0 (2026-11-26)

LOGLINEAR fits general loglinear and logit models, SAVE TRANSLATE writes SAS transport and dBASE files, and stacked plugin tables line up their columns on one Excel sheet.

- Excel export on one sheet: tables in a plugin's stacked layout line up their data columns, so the total of a means table stands under the total of the percentage tables.
- [SAVE TRANSLATE](docs/commands/save-translate.md) writes SAS transport files with `/TYPE=SAS /VERSION=X`: labels, date, time and datetime formats, and one missing value.
- [SAVE TRANSLATE](docs/commands/save-translate.md) writes dBASE III and IV files with `/TYPE=DB3` and `/TYPE=DB4`: fields from the print formats, dates as date fields, a missing number as asterisks.
- [LOGLINEAR](docs/commands/loglinear.md) fits general loglinear and logit models of a table of counts with contrasts for every factor (DEVIATION, SIMPLE, DIFFERENCE, HELMERT, REPEATED, POLYNOMIAL, SPECIAL and BASIS SPECIAL), cell covariates, cell weights and structural zeros, several DESIGNs with settings that carry over, and generalized residuals: cell counts with raw, standardized and adjusted residuals, the likelihood-ratio and Pearson tests, the design matrix, parameter estimates with z values and intervals and their correlation, the analysis of dispersion for a logit model, and residual plots.
- [GRAPH](docs/commands/graph.md) accepts `/TEMPLATE`: it is read and ignored with a note, since charts come as data.
- [CLUSTER](docs/commands/cluster.md) `/SAVE` works with `/MATRIX=IN`: the matrix of the active dataset's cases gives the membership variables.

## 0.50.0 (2026-11-26)

Nonlinear regression arrives with NLR and CNLR, the time series commands gain RMV, FIT and SHIFT VALUES, MCONVERT converts matrix data, and the window speaks Spanish.

- The window speaks Spanish: Edit > Settings > Language chooses System (the default, Spanish when the computer is set to Spanish), English or Español, and the change applies at once. The menus, toolbars, status bar, grids, the Settings dialog and the buttons of the dialogs follow it; syntax, output tables and command messages stay the same in every language. See [The language of the window](docs/window.md#the-language-of-the-window).
- The README is also in Spanish and Simplified Chinese.
- [RMV](docs/commands/rmv.md) copies series with their missing values filled in: `LINT` interpolates, `MEAN` and `MEDIAN` use the nearest valid values on each side, `SMEAN` the series mean and `TREND` a fitted line.
- [NLR](docs/commands/nlr.md) fits nonlinear models by least squares (Levenberg-Marquardt) to the model that [MODEL PROGRAM](docs/commands/model-program.md) and [DERIVATIVES](docs/commands/derivatives.md) define: iteration history, analysis of variance with R squared, estimates with asymptotic standard errors and 95% intervals, parameter correlations, FILE and OUTFILE for starting values, SAVE of predicted values, residuals and derivatives, and a check of the derivatives given against numerical ones. CLEAR MODEL PROGRAMS drops the programs.
- [SHIFT VALUES](docs/commands/shift-values.md) adds a variable holding the value of another variable from an earlier or later case, within each split group, with the dictionary entry of the original.
- [MCONVERT](docs/commands/mconvert.md) turns matrix data of covariances into correlations with standard deviations, and back, set by set, in the active dataset or a file.
- [FIT](docs/commands/fit.md) gives goodness-of-fit statistics of residual series from the time series commands: mean, absolute and squared errors, the Durbin-Watson statistic, percent errors against the observed series, and separate columns for a PREDICT period inside the series.
- [CNLR](docs/commands/cnlr.md) fits the same model under constraints: simple bounds, linear constraints and bounds on [CONSTRAINED FUNCTIONS](docs/commands/constrained-functions.md) computed from the parameters, with an optional LOSS function to minimize instead of the squared residuals and BOOTSTRAP for standard errors, correlations and 95% trimmed ranges. It gives the iteration history and, for squared residuals, the tables of NLR; FILE, OUTFILE and SAVE work as in NLR.

## 0.49.0 (2026-11-25)

GRAPH draws grouped high-low charts, MVA writes its filled data under SPLIT FILE, CURVEFIT can apply an earlier fit as it is, and INCLUDE keeps inline data intact.

- [MVA](docs/commands/mva.md) writes its OUTFILE under SPLIT FILE: each group is filled from its own estimates, all in one file.
- [GRAPH](docs/commands/graph.md) `/HILO` draws grouped high-low and high-low-close charts: with more than three series, each group of two or three stands beside the next in a category.
- `INCLUDE` reads the inline data of a file as it is: a data line that starts with a minus sign or a period keeps it, and fixed-format records no longer get a blank record between them.
- [CURVEFIT](docs/commands/curvefit.md) `/APPLY FIT` keeps the estimates of the earlier fit: the tables are the original ones, and the plot and the saved variables put its coefficients to use on the current data.

## 0.48.0 (2026-11-25)

GGRAPH draws error bars, and plugin presets can be corrected in place.

- [GGRAPH](docs/commands/ggraph.md) reads the interval functions `MEANCI`, `MEDIANCI`, `MEANSD`, `MEANSE` and `COUNTCI`: each gives a value and its high and low end, `VARSTOCASES` takes them in `HIGH` and `LOW` columns, and an `interval(position(region.spread.range(x*(low+high))))` element draws them as error bars around the other element.
- Plugin Settings: choose a preset, change its value or name and click **Save** to keep the change in that preset.
- Whole numbers in the plugin settings show without a decimal point, for example a population of 1300000.
- Style samples are black on white as in Excel, whatever the window's theme.

## 0.47.0 (2026-11-25)

The syntax editor finds and replaces text.

- The syntax editor finds and replaces text: Ctrl+F opens a find bar and Ctrl+H a replace row, with Match case, Whole word, F3 for the next match and Replace all. See [the window](docs/window.md#find-and-replace).

## 0.46.0 (2026-11-25)

Expressions read today's date and the page size, GLM names its saved variables per dependent variable, and MANOVA shows the decomposition and collinearity of its design.

- [MANOVA](docs/commands/manova.md) `/PRINT=DESIGN(DECOMP)` shows the triangular decomposition of the design and `DESIGN(COLLINEARITY)` its collinearity diagnostics.
- [GLM](docs/commands/glm.md) `/SAVE` names the new variable of each dependent variable, for example `PRED(p1 p2)`, also in the multivariate and repeated measures models.
- Expressions read the system variables $JDATE, $DATE, $DATE11 and $TIME (today and now) and $LENGTH and $WIDTH (the SET page size).

## 0.45.0 (2026-11-25)

UNIANOVA and GLM write their effects table as a data file, APPLY can repeat any earlier model of the session, and GGRAPH computes the percentile of grouped values.

- GGRAPH and XGRAPH compute GPTILE, the percentile of grouped values.
- `APPLY 'MOD_2'` repeats any earlier model of the session, not only the previous one: ACF, PACF, CCF, SEASON, EXSMOOTH, ARIMA, AREG, SPECTRA, 2SLS, TSPLOT, CASEPLOT, CURVEFIT, WLS and PPLOT number their models MOD_1, MOD_2, ... in the order the session runs them.
- [UNIANOVA](docs/commands/unianova.md) and GLM write the Tests of Between-Subjects Effects as a data file with `/OUTFILE EFFECT`.

## 0.44.0 (2026-11-25)

COXREG writes its coefficients and survival tables to files, and the robust covariance file of GLM holds the diagonal only again.

- [COXREG](docs/commands/coxreg.md) writes the coefficients of the final model and the survival table of every stratum (at the baseline, at the means and for each PATTERN line) with `/OUTFILE COEFF` and `TABLE`.
- [UNIANOVA](docs/commands/unianova.md) and GLM: the file of `/OUTFILE HCCOVB` holds the diagonal terms of the robust covariance matrix only, blank off the diagonal (0.43.0 wrote the whole matrix).

## 0.43.0 (2026-11-25)

UNIANOVA and GLM save their robust covariance matrix, and a plugin setting can hold for every data file.

- [UNIANOVA](docs/commands/unianova.md) and GLM write the robust covariance matrix of `/ROBUST` with `/OUTFILE HCCOVB`.
- A plugin setting can hold for every data file: the window keeps the last value chosen on the computer, also with no data open, and marks it (all data files) in Plugin Settings.

## 0.42.0 (2026-11-25)

AUTORECODE keeps its codes from file to file, ALTER TYPE reads more string formats, and ALSCAL can start from a saved configuration.
- [AUTORECODE](docs/commands/autorecode.md) saves its scheme to a template file (`/SAVE TEMPLATE`) and applies one (`/APPLY TEMPLATE`), so another file is recoded with the same codes and its new values get the next ones.
- [ALTER TYPE](docs/commands/alter-type.md) turns a string into a date (DATE, ADATE, EDATE, SDATE) or a number in the E, DOLLAR, PCT and N formats, as well as F, COMMA and DOT.
- ALSCAL `/FILE` starts the iterations from the coordinates (and, for INDSCAL, the subject weights) of a configuration file, such as the one its own OUTFILE writes.
- ONEWAY, PPLOT and SPCHART accept `/TEMPLATE` and ignore it with a note, as the other commands with charts do, so scripts that name a chart template run.

## 0.41.0 (2026-11-25)

More procedures write their parameter matrices to a file or dataset, and two more commands repeat with /APPLY.

- [REGRESSION](docs/commands/regression.md) writes the covariance (`/OUTFILE COVB`) or correlation (`CORB`) matrix of the coefficients of its last equation, with the estimates, standard errors, significances and degrees of freedom, to a file or dataset.
- [UNIANOVA](docs/commands/unianova.md) and GLM with one dependent variable write the parameter covariance matrix (`/OUTFILE COVB`), their correlation matrix (`CORB`) and the design matrix (`DESIGN`) to files or datasets.
- [GENLIN](docs/commands/genlin.md) writes the covariance or correlation matrix of its parameters, with the estimates, standard errors, significances and degrees of freedom, to a file or dataset (`/OUTFILE COVB=` or `CORB=`), and `/CRITERIA INITIAL=` reads start values from such a file or dataset, group by group under SPLIT FILE.
- [STRING](docs/commands/string.md) also writes the custom currency formats CCA to CCE, as SET defines them.
- CURVEFIT and WLS take `/APPLY`: the previous command's specifications run again on the same or new variables, with the changes the new command gives.

## 0.40.0 (2026-11-25)

DISCRIMINANT can work from a matrix file instead of the cases.

- [DISCRIMINANT](docs/commands/discriminant.md) `/MATRIX=IN` reads the group counts, means and pooled deviations and correlations of a matrix file: with `IN(*)` the analysis is made from the matrix alone, with a file or dataset name the cases of the active dataset are classified by it.
- [DISCRIMINANT](docs/commands/discriminant.md) `/MATRIX=OUT` writes each group's own deviations and correlations when `BOXM`, `GCOV` or `CLASSIFY=SEPARATE` is given, and `/MATRIX=IN` reads them back.

## 0.39.0 (2026-11-25)

Case influence in TREE works with every dependent in CHAID and CRT.

- [TREE](docs/commands/tree.md) `/INFLUENCE` also works with CRT and a nominal or ordinal dependent.
- [TREE](docs/commands/tree.md) `/INFLUENCE` also works with a scale dependent, in CHAID and in CRT.

## 0.38.1 (2026-11-25)

Two fixes to CHAID trees.

- TREE: exhaustive CHAID no longer stops with an error when an ordinal predictor has only its missing category in a node.
- TREE /INFLUENCE: the risk of a CHAID tree is the share of the cases (their frequencies) that the tree misclassifies, as without an influence.

## 0.38.0 (2026-11-24)

CHAID trees can split merged categories again and weigh cases by their influence.

- [TREE](docs/commands/tree.md) `/CHAID SPLITMERGED=YES`: a merged group of three or more categories is split again where that split is significant at `ALPHAMERGE`.
- [TREE](docs/commands/tree.md) `/INFLUENCE`: with CHAID and a nominal or ordinal dependent, each case counts in growing the tree by the value of an influence variable.

## 0.37.0 (2026-11-24)

TREE finds the nodes that answer best for a target category.

- [TREE](docs/commands/tree.md) `/TARGETRESPONSE`: for each target category, the terminal nodes ranked by their response rate, with the rule that leads to each, the cumulative response and whether it reaches a minimum rate you set, and a chart of the cumulative response.

## 0.36.0 (2026-11-23)

Plugins lay out tables of means more compactly and can offer their settings as a list.

- In a plugin's compact layout, a table of means shows each question in its mean row, with no row of its own above it, in Excel and on web pages.
- A plugin setting can offer a fixed set of values, chosen from a list in the plugin's settings.

## 0.35.0 (2026-11-23)

Undo and redo go more than one step.

- Undo goes back more than one change: Edit > Undo takes back up to the last 10 runs that changed the data, one at a time, and the data file that was open comes back with them. New Edit > Redo (Ctrl+Y or Ctrl+Shift+Z) does a run again; a new change ends the redo. Both menu items name the run they act on. `statscraft redo` and the MCP tool `redo` do the same as Edit > Redo, and `undo` in both goes one change further back on each call.

## 0.34.0 (2026-11-23)

The command pages are easier to use: even in length, with examples on the sample file and their output.

- The 20 most used commands, such as [FREQUENCIES](docs/commands/frequencies.md), [CTABLES](docs/commands/ctables.md) and [COMPUTE](docs/commands/compute.md), have examples on `survey.sav` with the table they give.
- [TREE](docs/commands/tree.md) describes all four growing methods: CHAID, exhaustive CHAID, CRT and QUEST.
- Completion in the syntax editor offers a function with its parenthesis inside an expression.
## 0.33.0 (2026-11-23)

The documentation is rewritten for users, with a sample file to follow along.

- [Getting started](docs/getting-started.md) goes from installing to an Excel workbook with a custom table, in the window, on the sample file `survey.sav`.
- The window guide lists every menu item with the command it runs, and explains custom tables step by step.
- [MANOVA](docs/commands/manova.md) draws boxplots, cell plots, normal plots, predicted means and residual plots.

## 0.32.0 (2026-11-23)

MANOVA can now save its cell statistics to a matrix file and run from one, and the help and documentation are easier to read.

- [MANOVA](docs/commands/manova.md) /MATRIX writes cell counts, means and pooled correlations to a matrix file, and runs an analysis from such a file or from a CORRELATIONS matrix.
- MANOVA /ANALYSIS runs several groups of analyses in one command, also with repeated measures.
- The help and the command pages describe only what Statscraft does and are easier to read on the documentation site.

## 0.31.0 (2026-11-23)

Multidimensional scaling with PROXSCAL can now be tied to outside variables or fixed coordinates, and repeated measures in GLM get profile plots.

- [PROXSCAL](docs/commands/proxscal.md) can build the common space from independent variables, or hold chosen coordinates fixed.
- PROXSCAL can start from coordinates in a file and plots how the independent variables correlate with the dimensions.
- [GLM](docs/commands/glm.md) draws profile plots of estimated marginal means for repeated measures designs.
- [SURVIVAL](docs/commands/survival.md) can write its life tables to a file.

## 0.30.0 (2026-11-23)

Classification trees can now weigh costs and profits, check themselves on held-out data, and write their rules as syntax or SQL. GLM repeated measures gets the full set of tests and saved values.

- [TREE](docs/commands/tree.md) writes the tree as rules: syntax you can run, SQL, or plain sentences.
- TREE takes misclassification costs, profits and adjusted priors, and validates a tree by split sample or cross-validation.
- TREE CHAID handles a scale dependent, and gain tables come by percentile as well as by node.
- [GLM](docs/commands/glm.md) with repeated measures takes EMMEANS, POSTHOC, contrasts, custom hypotheses, SAVE and the extra printed tables.
- [GENLIN](docs/commands/genlin.md) gives score tests with repeated measures, [GENLINMIXED](docs/commands/genlinmixed.md) fits fixed effects alone, and [ADP](docs/commands/adp.md) can build new predictors from correlated inputs.

## 0.29.0 (2026-11-23)

TREE grows QUEST trees, GLM fits several measures over one repeated measures design, and post hoc tests are faster and more accurate.

- [TREE](docs/commands/tree.md) /METHOD TYPE=QUEST grows binary trees for a nominal dependent.
- [GLM](docs/commands/glm.md) /MEASURE fits doubly multivariate repeated measures.
- Post hoc tests in ONEWAY, UNIANOVA and GLM run 10 to 40 times faster, and their critical values are now accurate with very few degrees of freedom.
- [NPAR TESTS](docs/commands/npar-tests.md) says at once when an exact test would take too long, and the exact tests that fit run faster.

## 0.28.0 (2026-11-22)

TREE grows CRT trees, UNIANOVA and GLM take random factors, and more procedures write matrix files.

- [TREE](docs/commands/tree.md) CRT grows binary trees for categorical or scale dependents, with priors, surrogate splits, pruning and predictor importance.
- [UNIANOVA](docs/commands/unianova.md) and GLM /RANDOM handle random factors, testing each effect against the right error term; the Univariate dialog offers them.
- FACTOR, DISCRIMINANT and CLUSTER write matrix files, and FACTOR reads a loading matrix.
- GENLIN gives profile likelihood intervals for the scale and the negative binomial parameter.
- NPAR TESTS gives the exact significance of the marginal homogeneity test.

## 0.27.0 (2026-11-22)

Correlations get confidence intervals, GENLIN gets profile likelihood intervals, more nonparametric tests are exact, and GLM tests for heteroskedasticity. The dialogs offer all of these.

- [CORRELATIONS](docs/commands/correlations.md) and NONPAR CORR give confidence intervals for each coefficient and write matrix files.
- [GENLIN](docs/commands/genlin.md) gives profile likelihood intervals and takes starting values.
- [NPAR TESTS](docs/commands/npar-tests.md) gives exact significances for the two-sample Kolmogorov-Smirnov, median, Kruskal-Wallis, Jonckheere-Terpstra, Friedman, Kendall's W and Cochran tests.
- [FACTOR](docs/commands/factor.md) analyzes the covariance matrix and writes matrix files; [DISCRIMINANT](docs/commands/discriminant.md) rotates its functions.
- UNIANOVA and GLM test for heteroskedasticity (Breusch-Pagan, F and White tests).

## 0.26.0 (2026-11-22)

UNIANOVA and GLM give robust standard errors, and optimal scaling groups variables into many categories more precisely.

- [UNIANOVA](docs/commands/unianova.md) and GLM /ROBUST give robust estimates and tests (HC0 to HC4).
- CATREG, CATPCA and related commands find the cut points of many normal-shaped groups precisely.
- The Multidimensional Unfolding dialog starts from, or fixes, coordinates read from a file.

## 0.25.0 (2026-11-22)

More procedures read and write matrix data files, BOOTSTRAP gains two resampling methods built on residuals, and the DM command names work.

- [REGRESSION](docs/commands/regression.md), ONEWAY, RELIABILITY and PARTIAL CORR read and write matrix data files.
- [BOOTSTRAP](docs/commands/bootstrap.md) resamples residuals (RESIDUAL and WILD).
- [PREFSCAL](docs/commands/prefscal.md) fixes row or column coordinates and starts from given ones.
- [TSMODEL](docs/commands/tsmodel.md) and TSAPPLY draw charts that compare the models, in syntax and in the dialogs.
- DMLOGISTIC, DMROC, DMTREE and DMTABLES run LOGISTIC REGRESSION, ROC, TREE and CTABLES.

## 0.24.0 (2026-11-21)

GENLIN, NOMREG, GLM and UNIANOVA show more of how their tests are built, and GLM tests an effect against an error term you choose.

- [GENLIN](docs/commands/genlin.md) prints estimable functions, L matrices, the iteration history and Lagrange multiplier tests.
- [NOMREG](docs/commands/nomreg.md) /TEST tests linear combinations of the parameters.
- [GLM](docs/commands/glm.md) and UNIANOVA print estimable functions and L matrices, and /TEST tests an effect against a chosen error term.
- The Univariate, Multivariate and Generalized Linear Models dialogs offer these tables.

## 0.23.0 (2026-11-21)

REGRESSION can fit a subset of cases and report on the rest, NOMREG gives more tables, and GLM post hoc tests take a chosen error term.

- [REGRESSION](docs/commands/regression.md) /SELECT fits the selected cases and reports predictions and residuals for all; the dialog has a selection variable.
- [NOMREG](docs/commands/nomreg.md) adds cell probabilities, measures of association and the iteration history, also in the dialog.
- GLM and UNIANOVA /POSTHOC take an error term with VS.

## 0.22.0 (2026-11-21)

REGRESSION tests sets of predictors, CROSSTABS writes its cells to a file, and GET and SAVE list how variables map.

- [REGRESSION](docs/commands/regression.md) /METHOD=TEST tests each set of predictors by its change in R square.
- [CROSSTABS](docs/commands/crosstabs.md) /WRITE writes one record per cell to the file named by the new [PROCEDURE OUTPUT](docs/commands/procedure-output.md) command.
- GET and SAVE /MAP list the variables with their names on both sides.
- GLM and UNIANOVA read a SPECIAL contrast matrix column by column, the first column being the constant.

## 0.21.0 (2026-11-21)

ONEWAY gains trend tests, more Levene tests and effects rows, RELIABILITY gives McDonald's omega, and LOGISTIC REGRESSION can fit a subset of cases. The dialogs have the new choices.

- [ONEWAY](docs/commands/oneway.md) splits the between-groups sum of squares into trends (/POLYNOMIAL) and adds fixed and random effects rows.
- ONEWAY /STATISTICS=HOMOGENEITY gives four Levene tests; scripts that read that table by column position should note its new second column.
- [RELIABILITY](docs/commands/reliability.md) /MODEL=OMEGA gives McDonald's omega.
- [LOGISTIC REGRESSION](docs/commands/logistic-regression.md) /SELECT fits the selected cases and reports the others.
- [DESCRIPTIVES](docs/commands/descriptives.md) /SORT orders the variables by any statistic.

## 0.20.6 (2026-11-20)

The window's Excel export now puts all tables on one sheet by default, Windows shows Statscraft's own icons for its data, syntax and output files, and the status bar shows the version.

## 0.20.5 (2026-11-20)

Fixes for exact tests, updates on Windows and sessions.

- CROSSTABS exact tests use memory in proportion to what the computer has free, so larger tables get exact results.
- Windows: Update in the window now installs reliably; a window of 0.20.4 or older needs the installer run once by hand.
- A file session recovers its output after an interrupted save.
- GET DATA /TYPE=TXT accepts /MAP after /VARIABLES.

## 0.20.4 (2026-11-20)

Plugin settings travel between computers, and OUTPUT MODIFY can hide a heading alone.

- Edit > Plugin Settings can export and import templates; `--plugin-template` and the MCP server apply one for a run.
- [OUTPUT MODIFY](docs/commands/output-modify.md) VISIBLE=NO on HEADINGS hides only the heading and keeps its tables; use OUTLINEHEADERS to hide both.

## 0.20.3 (2026-11-20)

Command line and MCP sessions keep their output between runs, so several runs can be exported once at the end, and plugins can be checked for updates from the command line.

## 0.20.2 (2026-11-19)

The command line and MCP server reach further into the open window: undo the last change, read its output, close a syntax window, and apply plugins to its workbook.

## 0.20.1 (2026-11-19)

The command line and MCP server export the open window's output to Excel, a web page or PDF, write charts as pictures, and can leave table titles out of the workbook.

## 0.20.0 (2026-11-19)

One Export dialog for the output, and plugins for agents.

- File > Export... writes Excel, a web page or PDF, all items or only the selected tables.
- The MCP server applies plugins to an agent's workbook and lists a plugin's settings.
- A plugin's own settings decide whether it writes comments, in the window and in Excel.
- On Linux, Update installs the new .deb package itself.

## 0.19.1 (2026-11-18)

On Windows, running a plugin no longer flashes a console window.

## 0.19.0 (2026-11-18)

Plugins can update themselves: the window checks once a day and offers an Update button. See [plugins](docs/plugins.md).

## 0.18.0 (2026-11-18)

A large release: generalized linear mixed models, classic MANOVA, neural networks, simulation, time series models, survey sampling and many more commands, with dialogs for nearly all of them.

- Models: [GENLINMIXED](docs/commands/genlinmixed.md), [MANOVA](docs/commands/manova.md), [VARCOMP](docs/commands/varcomp.md), [QUANTILE REGRESSION](docs/commands/quantile-regression.md), [PLS](docs/commands/pls.md), [CATREG](docs/commands/catreg.md), [PREFSCAL](docs/commands/prefscal.md), OVERALS and the older optimal scaling commands.
- Prediction: [MLP](docs/commands/mlp.md), [RBF](docs/commands/rbf.md), [KNN](docs/commands/knn.md), [NAIVEBAYES](docs/commands/naivebayes.md), [ROC ANALYSIS](docs/commands/roc-analysis.md), [AIM](docs/commands/aim.md), [SELECTPRED](docs/commands/selectpred.md), [ADP](docs/commands/adp.md), [OPTIMAL BINNING](docs/commands/optimal-binning.md), [RESPONSE RATE](docs/commands/response-rate.md).
- [BOOTSTRAP](docs/commands/bootstrap.md) for many procedures, exact and Monte Carlo tests in CROSSTABS, simulation with [SIMPLAN](docs/commands/simplan.md) and SIMRUN, and [TSMODEL](docs/commands/tsmodel.md) time series models.
- Surveys and quality: [CSPLAN](docs/commands/csplan.md) sampling with [CSSELECT](docs/commands/csselect.md), [CSCOXREG](docs/commands/cscoxreg.md), [PROPORTIONS](docs/commands/proportions.md), [SPCHART](docs/commands/spchart.md), [OLAP CUBES](docs/commands/olap-cubes.md), and conjoint studies with [CONJOINT](docs/commands/conjoint.md).
- Charts and output: [XGRAPH](docs/commands/xgraph.md), [GGRAPH](docs/commands/ggraph.md), [IGRAPH](docs/commands/igraph.md), the [OMS](docs/commands/oms.md) commands, and several plugins at once.

## 0.17.0 (2026-11-17)

CROSSTABS gets its full set of statistics, and TWOSTEP CLUSTER, DETECTANOMALY and CSORDINAL are new. Plugins gain design templates.

- [CROSSTABS](docs/commands/crosstabs.md) gives every statistic (kappa, risk, McNemar, Cochran-Mantel-Haenszel and the rest), a case processing summary, and runs fast on large tables; the dialog offers them all.
- [TWOSTEP CLUSTER](docs/commands/twostep-cluster.md) clusters cases from mixed variables, and [DETECTANOMALY](docs/commands/detectanomaly.md) finds unusual cases.
- [CSORDINAL](docs/commands/csordinal.md) fits ordinal regression on a complex sample.
- [AGGREGATE](docs/commands/aggregate.md) has the percentage, fraction and count functions; DATA LIST reads date and time fields; SAVE writes the compression asked for.
- Plugins: save settings as named design templates, one look per client.

## 0.16.0 (2026-11-16)

Plugins arrive: a program of your own can colour, comment and lay out custom tables, in the window and in Excel. SPECTRA, AREG and 2SLS are new.

- Plugins colour cells, add comments and set fonts, borders and column widths. See [plugins](docs/plugins.md).
- `statscraft run --xlsx FILE --plugin PROGRAM` applies a plugin to the workbook.
- Every part of the output can be shown or hidden in the navigator. See [the window](docs/window.md#what-the-output-shows).
- [SPECTRA](docs/commands/spectra.md), [AREG](docs/commands/areg.md) and [2SLS](docs/commands/2sls.md) for spectral analysis and regression with autocorrelated errors or instruments.
- On Linux the window follows the GNOME light or dark setting.

## 0.15.0 (2026-11-16)

Time series, Bayesian statistics, power analysis, newer nonparametric tests and categorical principal components, each with its dialogs.

- Time series: [EXSMOOTH](docs/commands/exsmooth.md), [ARIMA](docs/commands/arima.md), [ACF](docs/commands/acf.md), PACF, CCF, [SEASON](docs/commands/season.md), [CREATE](docs/commands/create.md), [TSET](docs/commands/tset.md), [TSPLOT](docs/commands/tsplot.md), [USE](docs/commands/use.md) and [PREDICT](docs/commands/predict.md).
- Bayesian statistics: [BAYES ONESAMPLE](docs/commands/bayes-onesample.md) and the other BAYES commands, from correlations to log-linear models.
- Power analysis: every POWER command, such as [POWER MEANS ONESAMPLE](docs/commands/power-means-onesample.md), with power curves; no data needed.
- [NPTESTS](docs/commands/nptests.md), [CATPCA](docs/commands/catpca.md) and [MULTIPLE CORRESPONDENCE](docs/commands/multiple-correspondence.md).
- [COMPARE DATASETS](docs/commands/compare-datasets.md) and [VALIDATEDATA](docs/commands/validatedata.md) for checking survey data.

## 0.14.0 (2026-11-15)

Stata files, multiple imputation, loglinear models and a set of new procedures, each with its dialog.

- [GET STATA](docs/commands/get-stata.md) reads Stata files and [SAVE TRANSLATE](docs/commands/save-translate.md) /TYPE=STATA writes them.
- [MULTIPLE IMPUTATION](docs/commands/multiple-imputation.md) makes completed copies of the data, and many procedures pool their results over them.
- [HILOGLINEAR](docs/commands/hiloglinear.md) and [GENLOG](docs/commands/genlog.md) fit loglinear models.
- [PROBIT](docs/commands/probit.md), [CURVEFIT](docs/commands/curvefit.md), [WLS](docs/commands/wls.md), [WEIGHTED KAPPA](docs/commands/weighted-kappa.md), [FLEISS MULTIRATER KAPPA](docs/commands/fleiss-multirater-kappa.md) and [RATIO STATISTICS](docs/commands/ratio-statistics.md).
- [CODEBOOK](docs/commands/codebook.md) and [SUMMARIZE](docs/commands/summarize.md).

## 0.13.0 (2026-11-15)

Survival analysis, distances and multidimensional scaling, and missing value analysis, each with its dialog.

- [KM](docs/commands/km.md), [SURVIVAL](docs/commands/survival.md) and [COXREG](docs/commands/coxreg.md), with [TIME PROGRAM](docs/commands/time-program.md) for time-dependent covariates.
- [PROXIMITIES](docs/commands/proximities.md), [PROXSCAL](docs/commands/proxscal.md) and [ALSCAL](docs/commands/alscal.md).
- [MVA](docs/commands/mva.md) describes missing values and estimates the data under them.
- LOGISTIC REGRESSION handles constant covariates and stepwise removal better.
- With SPLIT FILE, saved variables keep the values of every group.

## 0.12.0 (2026-11-14)

GLM fits multivariate models, complex samples get regression, and MIXED and GENLIN grow.

- [GLM](docs/commands/glm.md) with several dependent variables: multivariate tests, SSCP matrices and custom tests, also in the Multivariate dialog.
- [CSGLM](docs/commands/csglm.md) and [CSLOGISTIC](docs/commands/cslogistic.md) fit linear and logistic models on a complex sample.
- [MIXED](docs/commands/mixed.md) gains eleven covariance structures, Kenward-Roger degrees of freedom and predicted random effects.
- [GENLIN](docs/commands/genlin.md) /REPEATED fits generalized estimating equations.
- Runs sent to the open window read relative file names from the caller's folder.

## 0.11.0 (2026-11-13)

Generalized linear models, correspondence analysis, complex sample descriptives and a Graphs menu in the window.

- [GENLIN](docs/commands/genlin.md) fits generalized linear models for many distributions and links.
- [CORRESPONDENCE](docs/commands/correspondence.md) analyzes two-way tables.
- [CSPLAN](docs/commands/csplan.md), [CSDESCRIPTIVES](docs/commands/csdescriptives.md) and [CSTABULATE](docs/commands/cstabulate.md) estimate from complex samples.
- NOMREG steps through effects, PLUM tests custom hypotheses, MIXED gives estimated marginal means and custom tests.
- The window has a Graphs menu and new dialogs for regression, mixed models and complex samples. See [the window](docs/window.md#analyze).

## 0.10.0 (2026-11-13)

The GRAPH command arrives, along with PDF export, ordinal and multinomial regression and mixed models.

- [GRAPH](docs/commands/graph.md) draws bar, line, area, pie, error bar, Pareto, high-low and scatter charts and histograms, with panels.
- [PPLOT](docs/commands/pplot.md) and [ROC](docs/commands/roc.md) give probability plots and ROC curves.
- [OUTPUT EXPORT](docs/commands/output-export.md) writes PDF and picture files.
- [NOMREG](docs/commands/nomreg.md), [PLUM](docs/commands/plum.md) and [MIXED](docs/commands/mixed.md).
- [OUTPUT MODIFY](docs/commands/output-modify.md) edits output, and agents can add charts given as JSON. See [charts as input](docs/command-line.md#charts-as-input).

## 0.9.0 (2026-11-12)

Charts are drawn and can be edited in office programs, output can be saved, and every step an agent takes leaves syntax.

- The output window draws charts, and saves them as PNG or SVG. See [the window](docs/window.md#charts).
- Charts open as editable charts in Excel, Word and PowerPoint, and OUTPUT EXPORT writes Word and PowerPoint files.
- Output saves as a `.scout` file and opens again (OUTPUT SAVE, OUTPUT OPEN).
- Each agent run is added to an Agent syntax window, and the MCP server can read and edit syntax windows. See [the MCP server](docs/mcp.md#every-step-leaves-syntax).
- AI apps are connected in Edit > Settings > AI agents, including agents inside WSL. See [Connect your AI agent](docs/connect.md).

## 0.8.1 (2026-11-12)

Help > Connect an AI agent connects Statscraft to AI apps with clicks, and the Data View stays evenly spaced in very large files.

## 0.8.0 (2026-11-12)

AI agents can now work with Statscraft through an MCP server.

- `statscraft mcp` runs the MCP server. See [the MCP server](docs/mcp.md).
- `statscraft connect` adds it to the AI apps on your computer. See [Connect your AI agent](docs/connect.md).
- Each release has a one-click bundle for Claude Desktop, a Claude Code plugin and the `statscraft-analysis` skill.
- Each dataset has its own data window and each output document its own output window.
- REGRESSION, FACTOR, MEANS, RECODE, COUNT and DESCRIPTIVES are faster on large data.

## 0.7.0 (2026-11-12)

Tables show variable and value labels, names or both, as SET TVARS and TNUMBERS choose, and every dialog ends with the same OK, Paste and Cancel buttons.

## 0.6.0 (2026-11-12)

The [MATRIX](docs/commands/matrix.md) language arrives, transformations know 185 functions, and SET BLANKS, EPOCH, FUZZBITS and SCALEMIN take effect.

## 0.5.0 (2026-11-12)

New procedures, input programs and output commands, with a portable Windows build and a macOS app.

- [FACTOR](docs/commands/factor.md), QUICK CLUSTER, [CLUSTER](docs/commands/cluster.md), [DISCRIMINANT](docs/commands/discriminant.md), [LOGISTIC REGRESSION](docs/commands/logistic-regression.md), [UNIANOVA](docs/commands/unianova.md), [GLM](docs/commands/glm.md) and ANOVA.
- [INPUT PROGRAM](docs/commands/input-program.md), FILE TYPE, REPEATING DATA and the other input program commands.
- MATRIX DATA, REPORT and the OUTPUT commands, which export to Excel, HTML, text and CSV.
- Dialogs for these procedures in the window.
- A portable Windows ZIP and a macOS app, both updating from the window.

## 0.4.0 (2026-11-11)

The window asks before closing unsaved work, has one Settings dialog, and gains grid selection and more dialogs.

- Nothing unsaved closes without asking.
- Edit > Settings holds the editor, grid, output and update settings.
- Cells, headers and row numbers can be selected with the mouse, and Delete clears them.
- Dialogs for Linear Regression, Reliability Analysis, the nonparametric tests and Partial Correlations.
- New commands: TITLE, SUBTITLE, PRINT, WRITE, XSAVE and more.

## 0.3.0 (2026-11-11)

More procedures, restructuring and merging, and Excel files in and out.

- [REGRESSION](docs/commands/regression.md), [RELIABILITY](docs/commands/reliability.md), [NPAR TESTS](docs/commands/npar-tests.md), PARTIAL CORR, [MULT RESPONSE](docs/commands/mult-response.md) and [TREE](docs/commands/tree.md).
- VARSTOCASES, CASESTOVARS, FLIP, UPDATE, ADD FILES and MATCH FILES.
- GET DATA reads Excel workbooks; SAVE TRANSLATE writes CSV, tab-delimited text and Excel.
- Dates, times and currencies show in their formats in tables, the Data tab and Excel.
- Command line sessions keep settings, the working folder and random numbers between runs.

## 0.2.0 (2026-11-11)

The Statscraft name and look everywhere, right-click menus in the grids, and more CTABLES formats.

- A new app icon, colours and bundled fonts.
- Right-click menus in the Data and Variables tabs.
- INCLUDE and INSERT read the file at once, so a macro library's macros can be called right after it.
- [CTABLES](docs/commands/ctables.md) has more summary formats and dates in titles.

## 0.1.1 (2026-11-10)

FREQUENCIES and RANK are complete, database connections are encrypted and faster, and the window gains the Variables tab.

- [FREQUENCIES](docs/commands/frequencies.md) and [RANK](docs/commands/rank.md) run with every subcommand.
- Database connections use TLS and store and read large datasets much faster.
- The Variables tab with its editors, and Rank, Automatic Recode and Split File dialogs.
- Syntax editor themes.
- Macros last across the runs of a session.

## 0.1.0 (2026-11-10, early release)

The first version for people who want to try Statscraft and tell us what breaks. Please report problems on the Issues page of the GitHub repository.

- Reads and writes .sav and .zsav files, with labels, missing values, multiple response sets and dates.
- Runs the statistics command syntax: macros, transformations, and procedures from FREQUENCIES to CTABLES.
- Custom tables with nesting, totals, multiple response sets and significance tests.
- A desktop window with data, syntax and output views, and a command line built for scripts and AI agents.
- Stores datasets in SQLite, PostgreSQL, MySQL, MariaDB or Dolt.
