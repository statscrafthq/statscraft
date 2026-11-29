# More dialogs, part conj (filled by key; see dialogs-more.ftl for the shared ones).
# Conjoint, neural networks, correspondence, categorical regression and PCA, multiple correspondence.

## Conjoint: titles and messages

more-conj-title-generate = Generate Orthogonal Design
more-conj-title-display = Display Orthogonal Design
more-conj-title-conjoint = Conjoint
more-conj-give-name = give { $what } a name
more-conj-bad-factor-name = { $name } cannot name a factor
more-conj-factor-n = factor { $n }
more-conj-named-twice = { $name } is named twice
more-conj-levels-count = { $name } needs 2 to 9 levels
more-conj-level-number = level { $n } of { $name } needs a number
more-conj-level-twice = { $name } has the level { $value } twice
more-conj-too-many-levels = the factors have more than 90 levels in all
more-conj-what-minimum-cases = the minimum number of cases
more-conj-what-holdout-cases = the number of holdout cases
more-conj-what-minimum = the minimum
more-conj-what-holdout = the holdout count
more-conj-more-than-combinations = { $what } is more than the { $full } combinations of the levels
more-conj-what-seed = the seed
more-conj-seed-max = the seed must be at most 1999999999
more-conj-choose-plan-out = choose the file for the plan
more-conj-active-not-factors = the variables of the active data are not these factors: replace it or save to a file
more-conj-give-responses = give the response variables
more-conj-not-variable-name = { $name } is not a variable name
more-conj-choose-plan-file = choose the plan file
more-conj-choose-data-file = choose the data file
more-conj-active-both = the active data cannot be both the plan and the responses: use a file for one
more-conj-not-factor-name = { $name } is not a factor name
more-conj-listed-twice = { $name } is listed twice
more-conj-not-in-plan = { $name } is not a factor of the plan
more-conj-ideal-levels = { $name } has { $levels } levels; IDEAL and ANTIIDEAL need at least three

## Conjoint: choices

more-conj-replace-active = Replace the active data
more-conj-save-file = Save to a data file
more-conj-add-active = Add to the active data (its variables must be these factors)
more-conj-format-list = A list of the profiles
more-conj-format-card = One card for each profile
more-conj-format-both = The list and the cards
more-conj-record-score = A score for each profile (higher is better)
more-conj-record-rank = A rank for each profile (1 is best)
more-conj-record-sequence = The profile numbers, from the best down to the worst
more-conj-model-discrete = Discrete: a utility for each level
more-conj-model-linear = Linear: utility rises or falls with the value
more-conj-model-ideal = Ideal point: best at a value in between
more-conj-model-antiideal = Anti-ideal point: worst at a value in between
more-conj-direction-none = No expectation
more-conj-direction-more = More is better
more-conj-direction-less = Less is better
more-conj-print-all = Analysis and simulations
more-conj-print-analysis = Analysis only
more-conj-print-simulation = Simulations only
more-conj-print-none = Nothing
more-conj-plot-none = No charts
more-conj-plot-summary = Charts of the group
more-conj-plot-subject = Charts of each subject
more-conj-plot-all = Both

## Conjoint: dialog

more-conj-active-data = The active data
more-conj-a-data-file = A data file
more-conj-factor-of = Factor { $n } of { $count }
more-conj-previous = Previous
more-conj-next = Next
more-conj-new-factor = New factor
more-conj-remove-factor = Remove factor
more-conj-name = Name
more-conj-label = Label
more-conj-levels-hint = Levels: a number and, if you like, a label to show for it
more-conj-value = Value
more-conj-remove-level = Remove the level
more-conj-add-level = Add level
more-conj-plan = Plan
more-conj-fewest-profiles = Fewest profiles
more-conj-fewest-hint = Empty makes the smallest balanced plan; more profiles are made when the plan can have them
more-conj-holdout-profiles = Holdout profiles
more-conj-mix-holdouts = Mix the holdouts in among the plan's profiles
more-conj-random-seed = Random seed
more-conj-seed-hint = Empty uses the session's seed; the same seed makes the same plan again
more-conj-put-plan = Put the plan
more-conj-file = File
more-conj-display-hint = Shows the profiles of the active data, a plan from Generate or one typed in
more-conj-display-factors = Factors (empty shows every factor)
more-conj-format = Format
more-conj-title-lines = Title (one line each)
more-conj-footer-lines = Footer (one line each)
more-conj-card-hint = On a card, )CARD in a line is replaced by the number of the profile
more-conj-cards-file = Write the cards to a text file instead of showing them (optional)
more-conj-text-file = Text file
more-conj-responses-in = Responses are in
more-conj-how-recorded = How the responses are recorded
more-conj-response-variables = Response variables
more-conj-responses-hint = One for each profile of the plan that is rated, in the plan's order; TO is allowed
more-conj-subject = Subject variable (optional)
more-conj-subject-hint = Consecutive cases with one value are one subject; without it all cases are one
more-conj-left-out-discrete = A factor left out is analyzed as discrete
more-conj-add-plan-factors = Add the plan's factors
more-conj-remove = Remove
more-conj-print = Print
more-conj-summary-only = Only the group's tables, not each subject's
more-conj-utilities = Save the utilities of each subject to a data file (optional)
more-conj-add-picked = Add picked

## Neural networks: choices

more-nn-level-data = From the data
more-nn-standardized = Standardized
more-nn-normalized = Normalized (0 to 1)
more-nn-adjnormalized = Adjusted normalized (-1 to 1)
more-nn-none = None
more-nn-default = Default
more-nn-network-info = Network information
more-nn-model-summary = Model summary
more-nn-classification = Classification
more-nn-parameter-estimates = Parameter estimates
more-nn-importance = Variable importance
more-nn-network-diagram = Network diagram
more-nn-predicted-by-observed = Predicted by observed
more-nn-residual-by-predicted = Residual by predicted
more-nn-roc = ROC curve
more-nn-gain = Cumulative gains
more-nn-lift = Lift
more-nn-tanh = Hyperbolic tangent
more-nn-sigmoid = Sigmoid
more-nn-default-dependents = Default for the dependents
more-nn-identity = Identity
more-nn-softmax = Softmax
more-nn-batch = Batch
more-nn-online = Online
more-nn-minibatch = Mini-batch
more-nn-default-training = Default for the training type
more-nn-gradient-descent = Gradient descent
more-nn-scaled-conjugate = Scaled conjugate gradient
more-nn-nrbf = Normalized radial basis function
more-nn-orbf = Ordinary radial basis function

## Neural networks: messages

more-nn-bad-name = { $name } cannot name { $what }
more-nn-need-dependent = add at least one dependent variable
more-nn-need-predictor = add at least one factor or covariate
more-nn-two-roles = { $name } has two roles; keep it in one
more-nn-dependents = Dependent variables
more-nn-give = give { $what }
more-nn-what-training = the training share
more-nn-what-testing = the testing share
more-nn-what-holdout = the holdout share
more-nn-what-predicted = a predicted value
more-nn-what-pseudoprob = a pseudo-probability
more-nn-what-fewest-units = the fewest units
more-nn-what-most-units = the most units
more-nn-units-order = the fewest units must be below the most
more-nn-what-units = the number of units
more-nn-give-layer-units = give the number of units of each layer
more-nn-online-gradient = online and mini-batch training use gradient descent
more-nn-what-batch = the mini-batch size
more-nn-what-steps = the steps without improvement
more-nn-what-time = the time limit
more-nn-what-passes = the most passes
more-nn-units-above = the fewest units is above the most
more-nn-give-units = give the number of units
more-nn-what-overlap = the overlap
more-nn-overlap-positive = the overlap must be above 0

## Neural networks: dialog

more-nn-dependents-are = Dependents are
more-nn-rescaling = Rescaling
more-nn-scale-dependents = Scale dependents
more-nn-random-training = At random, training
more-nn-testing = testing
more-nn-holdout = holdout
more-nn-by-variable = By a variable (above 0 trains, 0 tests, below 0 holds out)
more-nn-tables = Tables
more-nn-charts = Charts
more-nn-predicted = Predicted value or category
more-nn-names = Names, one per dependent
more-nn-names-hint = Left empty, the names are the command's own
more-nn-pseudoprob = Pseudo-probabilities of categorical dependents
more-nn-roots = Name roots, one per dependent
more-nn-architecture = Architecture
more-nn-units-from = Choose the units of one layer, from
more-two-to = to
more-nn-set-layers = Set the layers myself
more-nn-hidden-layers = Hidden layers
more-nn-auto-units = Let the command choose the units
more-nn-units-layer-1 = Units in layer 1
more-nn-layer-2 = layer 2
more-nn-hidden-units = Hidden units
more-nn-output-units = Output units
more-nn-training = Training
more-nn-batch-size = Mini-batch size
more-nn-batch-hint = Left empty, the size is chosen from the number of cases
more-nn-optimization = Optimization
more-nn-stop-after = Stop after
more-nn-steps = steps without a new lowest error
more-nn-minutes = minutes (empty: no time limit)
more-nn-passes = passes over the data (empty: by the number of weights)
more-nn-search-units = Search the number of units, from
more-nn-search-hint = Leave both empty to let the command set the limits
more-nn-fixed-units = Fixed number of units
more-nn-overlap = Overlap of the units (empty: automatic)

## Correspondence: choices

more-corr-chi-square = Chi-square
more-corr-euclid-both = Euclidean, row and column means removed
more-corr-euclid-row = Euclidean, row means removed
more-corr-euclid-column = Euclidean, column means removed
more-corr-euclid-row-totals = Euclidean, equal row totals, row means removed
more-corr-euclid-column-totals = Euclidean, equal column totals, column means removed
more-corr-symmetrical = Symmetrical
more-corr-principal = Principal
more-corr-row-principal = Row principal
more-corr-column-principal = Column principal
more-corr-custom = Custom value
more-corr-table = Correspondence table
more-corr-row-profiles = Row profiles
more-corr-column-profiles = Column profiles
more-corr-row-overview = Overview of row points
more-corr-column-overview = Overview of column points
more-corr-row-confidence = Confidence of row points
more-corr-column-confidence = Confidence of column points
more-corr-row-points = Row points
more-corr-column-points = Column points
more-corr-row-transformed = Transformed row categories
more-corr-column-transformed = Transformed column categories

## Correspondence: messages

more-corr-give-smallest = give the smallest category value of { $name }
more-corr-smallest-whole = the smallest category value of { $name } must be a whole number
more-corr-give-largest = give the largest category value of { $name }
more-corr-largest-whole = the largest category value of { $name } must be a whole number
more-corr-smallest-above = the smallest category value of { $name } is above the largest
more-corr-too-many = the range of { $name } holds more than 10000 categories
more-corr-supplementary-many = { $name } has more than 200 supplementary categories
more-corr-equal-many = { $name } has more than 200 categories in equal groups
more-corr-group-two = equal group { $group } of { $name } needs at least two categories
more-corr-two-active = { $name } needs at least two active categories (an equal group counts as one)
more-corr-choose-row = choose the row variable
more-corr-choose-column = choose the column variable
more-corr-string = { $name } is a string; the command needs numbers
more-corr-both = { $name } cannot be both the row and the column variable
more-corr-dimensions-below = the number of dimensions must be below 1000000000
more-corr-what-normalization = the normalization value
more-corr-normalization-range = the normalization value lies from -1 to 1
more-corr-what-permuted = the dimensions of the permuted tables
more-corr-permuted-below = the dimensions of the permuted tables must be below 1000000000
more-corr-label-length = the label length is a whole number of 0 or more
more-corr-range-two = plotting a range of dimensions needs at least two
more-corr-what-first = the first plotted dimension
more-corr-first-below = the first plotted dimension must be below the number of dimensions ({ $dims })
more-corr-what-last = the last plotted dimension
more-corr-last-range = the last plotted dimension must be above the first and at most { $dims }

## Correspondence: dialog

more-corr-row-variable = Row variable
more-corr-column-variable = Column variable
more-corr-row-categories = Row categories
more-corr-column-categories = Column categories
more-corr-dimensions = Dimensions in the solution
more-corr-distance = Distance
more-corr-normalization = Normalization
more-corr-custom-hint = A custom value runs from -1 (column principal) to 1 (row principal)
more-corr-permuted = Permuted tables, up to dimension
more-corr-not-principal = Not drawn with principal normalization
more-corr-longest-label = Longest label, empty for full labels
more-corr-only-dimensions = Only dimensions from
more-corr-to = to
more-corr-last-hint = An empty last dimension plots up to the highest one
more-corr-range-from = Range from
more-corr-choose-first = Choose the variable and give its range first
more-corr-give-range = Give the smallest and largest category value
more-corr-active = Active
more-corr-supplementary = Supplementary
more-corr-equal-group = Equal group { $group }

## Categorical PCA: choices

more-catpca-spline-ordinal = Spline ordinal
more-catpca-spline-nominal = Spline nominal
more-catpca-multiple-nominal = Multiple nominal
more-catpca-numeric = Numeric
more-catpca-own-start = The command's own start
more-catpca-start-file = Start from a file
more-catpca-fixed-file = Fixed to a file
more-catpca-rotation-none = None
more-catpca-direct-oblimin = Direct oblimin
more-catpca-corr-quantified = Correlations of quantified variables
more-catpca-descriptives = Descriptives
more-catpca-loadings = Component loadings
more-catpca-corr-original = Correlations of original variables
more-catpca-quantifications = Category quantifications
more-catpca-vaf = Variance accounted for
more-catpca-object-points = Object points
more-catpca-category-points = Category points
more-catpca-joint-category-points = Joint category points
more-catpca-transformations = Transformations
more-catpca-residuals = Residuals
more-catpca-biplot = Biplot
more-catpca-triplot = Triplot
more-catpca-projected-centroids = Projected centroids
more-catpca-quantified-variables = Quantified variables
more-catpca-approximations = Approximations
more-catpca-recoded-data = Recoded data

## Categorical PCA: messages

more-catpca-what-degree = the spline degree of { $name }
more-catpca-degree-range = the spline degree of { $name } goes from 1 to { $most }
more-catpca-what-knots = the interior knots of { $name }
more-catpca-fixed-no-cases = a fixed configuration takes no supplementary cases
more-catpca-fixed-no-variables = a fixed configuration takes no supplementary variables
more-catpca-choose-configuration = choose the configuration file
more-catpca-fixed-scale = a fixed configuration keeps its own scale; leave the normalization at variable principal
more-catpca-rotation-dimensions = a rotation needs at least two dimensions
more-catpca-rotation-variables = a rotation needs two active variables that are not multiple nominal
more-catpca-what-kappa = the kappa of promax
more-catpca-kappa-range = the kappa of promax lies from 1 to below 10000
more-catpca-what-delta = the delta of oblimin
more-catpca-delta-range = the delta of oblimin is at most 0.8
more-catpca-choose-projected = choose the variable whose centroids are projected
more-catpca-projected-onto = projected centroids need a variable that is not multiple nominal to project onto

## Categorical PCA: dialog

more-catpca-analysis-variables = Analysis variables
more-catpca-scaling-level = Scaling level
more-catpca-degree = degree
more-catpca-knots = knots
more-catpca-spline-hint = A spline has a degree from 1 and interior knots from 0
more-catpca-labeling-variables = Labeling variables (optional)
more-catpca-labeling-hint = Not analyzed; they label objects or are listed beside the object scores
more-catpca-supplementary-cases = Supplementary cases
more-catpca-cases-hint = Case numbers, ranges as 4-9; they are placed after the fit
more-catpca-configuration-file = Configuration file
more-catpca-configuration-hint = Its first numeric variables give the scores, one per dimension and case
more-catpca-rotation = Rotation
more-catpca-method = Method
more-catpca-rotation-hint = Promax kappa from 1 to below 10000; oblimin delta at most 0.8
more-catpca-kaiser = Kaiser normalization
more-catpca-sort-loadings = Sort loadings by size
more-catpca-root-hint = Multiple nominal variables keep 3 characters of the root of quantified variables
more-catpca-write-files = Write to Files
more-catpca-not-independent = Not drawn with independent normalization
more-catpca-biplot-centroids = Biplot with centroids instead of loadings
more-catpca-project-centroids = Project the centroids of
more-catpca-choose = choose
more-catpca-object-labels = Object points labeled by (none: case numbers)
more-catpca-loadings-of = Loadings of
more-catpca-onto = Onto the vectors of
more-catpca-plot-of = { $plot } of
more-catpca-loading-centroids = With centroids of multiple nominal variables
more-catpca-biplot-labels = Biplot objects labeled by (none: case numbers)
more-catpca-triplot-labels = Triplot objects labeled by (none: case numbers)
more-catpca-none-checked = No variable checked plots every variable the plot can show
more-catpca-dimensions-hint = Only multiple nominal variables have more than one dimension to plot

## Categorical regression

more-catreg-leave-out = Leave the case out
more-catreg-fill-mode = Fill in the mode
more-catreg-fill-category = Fill in an extra category
more-catreg-numerical-first = Fit every variable as numeric first
more-catreg-standardized = From the standardized codes
more-catreg-penalty-none = None
more-catreg-elastic-net = Elastic net
more-catreg-resample-none = None
more-catreg-cross-validation = Cross validation
more-catreg-model-summary = Model summary
more-catreg-coefficients = Coefficients
more-catreg-anova = Analysis of variance
more-catreg-corr-quantified = Correlations of quantified predictors
more-catreg-corr-original = Correlations of original predictors
more-catreg-penalty-table = Penalty table (with a penalty)
more-catreg-predicted = Predicted values
more-catreg-what-start = the start of the { $penalty } penalty
more-catreg-what-stop = the stop of the { $penalty } penalty
more-catreg-what-step = the step of the { $penalty } penalty
more-catreg-penalty-range = the { $penalty } penalties need 0 <= start <= stop and a positive step (0 only when stop equals start)
more-catreg-penalty-many = the { $penalty } penalties have too many values
more-catreg-set-dependent = set the dependent variable
more-catreg-add-independent = add at least one independent variable
more-catreg-dependent-twice = { $name } cannot also be an independent variable
more-catreg-what-convergence = the convergence criterion
more-catreg-convergence-range = the convergence criterion lies from 0.000001 to 0.1
more-catreg-what-folds = the number of folds
more-catreg-what-samples = the number of samples
more-catreg-dependent = Dependent variable
more-catreg-independents = Independent variables
more-catreg-variable = Variable
more-catreg-recode = Recode
more-catreg-even-counts = even counts
more-catreg-width = width
more-catreg-codes-hint = Codes are whole numbers from 1; fractions are cut into 7 groups unless recoded
more-catreg-stop-fit = Stop when the fit improves less than
more-catreg-convergence-hint = From 0.000001 to 0.1
more-catreg-start = Start
more-catreg-penalty = Penalty
more-catreg-penalties = Penalties
more-catreg-range-hint = Each value from start to stop by step makes a model
more-catreg-prediction-error = Prediction error
more-catreg-folds = Folds
more-catreg-samples = Samples
more-catreg-resample-hint = Empty: 10 folds or 50 samples
more-catreg-needs-penalty = The penalty table needs a penalty
more-catreg-quantifications-of = Quantifications of
more-catreg-none-checked = None checked: every variable
more-catreg-residuals-predictors = Residuals of the predictors
more-catreg-coefficients-penalty = Coefficients against the penalty
more-catreg-none-checked-list = None checked in a list: every variable
more-catreg-range-from = { $penalty }: from
more-catreg-by = by

## Multiple correspondence

more-mca-discrimination = Discrimination measures
more-mca-objects-centroids = Objects and centroids
more-mca-biplot-centroids = Biplot centroids of
more-mca-none-checked = No variable checked plots every analysis variable
