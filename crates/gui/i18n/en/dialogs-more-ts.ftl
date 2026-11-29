# More dialogs, part ts (filled by key; see dialogs-more.ftl for the shared ones).

## Window titles

more-ts-title-auto = Autocorrelations
more-ts-title-cross = Cross-Correlations
more-ts-title-season = Seasonal Decomposition
more-ts-title-create = Create Time Series
more-ts-title-options = Time Series Options
more-ts-title-dates = Define Dates
more-ts-title-smoothing = Exponential Smoothing
more-ts-title-forecast = Forecast Period
more-ts-title-range = Select Cases by Time Range
more-ts-title-case-plots = Case Plots
more-ts-title-sequence = Sequence Charts
more-ts-title-spectra = Spectral Analysis
more-ts-title-areg = Autoregression
more-ts-title-2sls = 2-Stage Least Squares
more-ts-title-tsmodel = Create Models
more-ts-title-tsapply = Apply Models

## Autocorrelations and cross-correlations

more-ts-autocorrelations = Autocorrelations
more-ts-partial = Partial autocorrelations
more-ts-both = Both
more-ts-series = Series
more-ts-paired = Each series is paired with each one after it
more-ts-show = Show
more-ts-most-lags = Most lags
more-ts-empty-tset-7 = Empty: the TSET setting, at first 7
more-ts-empty-tset-16 = Empty: the TSET setting, at first 16
more-ts-se-autocorrelations = Standard errors of the autocorrelations
more-ts-independence = Independence (white noise)
more-ts-bartlett-ma = Bartlett (moving average)
more-ts-transform = Transform
more-ts-natural-log-before = Natural log (before differencing)
more-ts-difference-degree = Difference, degree
more-ts-seasonal-difference-degree = Seasonal difference, degree
more-ts-period-lower = period
more-ts-empty-period-tset = An empty period takes TSET PERIOD or the date variables
more-ts-what-max-lag = the maximum lag
more-ts-what-diff = the degree of differencing
more-ts-what-sdiff = the degree of seasonal differencing
more-ts-what-period = the period
more-ts-two-series = add at least two series

## Seasonal decomposition

more-ts-additive = Additive
more-ts-multiplicative = Multiplicative
more-ts-ma-even = Moving average for an even period
more-ts-ma-plus-one = Over the period plus 1, half weight at both ends
more-ts-ma-equal = Over the period, equal weights
more-ts-period = Period
more-ts-empty-tset-period = Empty: TSET PERIOD or the date variables

## Create time series

more-ts-new-series = New series
more-ts-none-yet = none yet: pick series, choose a function and add them
more-ts-names-blanks = Names are separated by blanks: FFT makes two, a range of lags one per order
more-ts-add-picked = Add picked series
more-ts-pick-pairs = Pick the real and imaginary parts in pairs
more-ts-fn-csum = Running total
more-ts-fn-diff = Difference
more-ts-fn-sdiff = Seasonal difference
more-ts-fn-lag = Lag
more-ts-fn-lead = Lead
more-ts-fn-ma = Centered moving average
more-ts-fn-rmed = Running median
more-ts-fn-pma = Prior moving average
more-ts-fn-t4253h = Smoothing (T4253H)
more-ts-fn-fft = Fast Fourier transform
more-ts-fn-ifft = Inverse Fourier transform
more-ts-order = Order
more-ts-last-order = Last order
more-ts-span = Span
more-ts-min-span = Minimum span
more-ts-what-fn-part = the { $part } of { $function }
more-ts-type-what = type { $what }
more-ts-at-least-order = { $what } must be at least the order
more-ts-at-most-span = { $what } must be at most the span
more-ts-give-names =
    { $function } of { $series } makes { $count } series: give { $count } new { $count ->
        [one] name
       *[other] names
    }
more-ts-cannot-name = { $name } cannot name a variable
more-ts-already-variable = { $name } is already a variable
more-ts-given-twice = { $name } is given twice
more-ts-one-new-series = add at least one new series

## Time series options

more-ts-newvar-current = Save them, replacing those of the last procedure
more-ts-newvar-none = Do not save them
more-ts-newvar-all = Save them, keeping the earlier ones
more-ts-print-default = Default
more-ts-print-brief = Brief
more-ts-print-detailed = Detailed
more-ts-what-most-new = the most new variables
more-ts-what-most-auto = the most autocorrelation lags
more-ts-what-most-cross = the most cross-correlation lags
more-ts-change-setting = change a setting, or start from the defaults
more-ts-only-changed = Only the settings you change are written; the others keep their session values
more-ts-reset-first = First put every setting back to its starting value
more-ts-new-variables = New variables
more-ts-most-new-vars = Most new variables per procedure
more-ts-most-auto-lags = Most autocorrelation lags
more-ts-most-cross-lags = Most cross-correlation lags
more-ts-confidence = Confidence level (%)
more-ts-bartlett-se = Bartlett standard errors for autocorrelations

## Define dates

more-ts-year = Year
more-ts-quarter = Quarter
more-ts-month = Month
more-ts-week = Week
more-ts-day = Day
more-ts-hour = Hour
more-ts-minute = Minute
more-ts-second = Second
more-ts-cycle = Cycle
more-ts-observation = Observation
more-ts-unit-obs = obs
more-ts-cases-are = Cases are
more-ts-cases-years = Years
more-ts-cases-years-quarters = Years, quarters
more-ts-cases-years-months = Years, months
more-ts-cases-years-quarters-months = Years, quarters, months
more-ts-cases-days = Days
more-ts-cases-weeks-days = Weeks, days
more-ts-cases-weeks-workdays-5 = Weeks, work days (5)
more-ts-cases-weeks-workdays-6 = Weeks, work days (6)
more-ts-cases-hours = Hours
more-ts-cases-days-hours = Days, hours
more-ts-cases-days-workhours = Days, work hours (8)
more-ts-cases-weeks-days-hours = Weeks, days, hours
more-ts-cases-weeks-workdays-hours = Weeks, work days (5), hours (8)
more-ts-cases-minutes = Minutes
more-ts-cases-hours-minutes = Hours, minutes
more-ts-cases-days-hours-minutes = Days, hours, minutes
more-ts-cases-seconds = Seconds
more-ts-cases-minutes-seconds = Minutes, seconds
more-ts-cases-hours-minutes-seconds = Hours, minutes, seconds
more-ts-cases-cycles = Cycles of a period you choose
more-ts-first-case = First case
more-ts-obs-per-cycle = Observations per cycle
more-ts-dates-note = Empty: the first value of its kind. Earlier date variables are replaced.
more-ts-what-cycle-period = the period of the cycle
more-ts-type-cycle-period = type the period of the cycle
more-ts-what-first = the first { $part }
more-ts-from-to = { $what } must be from { $low } to { $high }

## Exponential smoothing

more-ts-needs-period = a seasonal model needs a period: type it, or define dates first
more-ts-model-nn = Simple: no trend, no season
more-ts-model-na = No trend, additive season
more-ts-model-nm = No trend, multiplicative season
more-ts-model-ln = Holt: linear trend, no season
more-ts-model-la = Linear trend, additive season
more-ts-model-lm = Winters: linear trend, multiplicative season
more-ts-model-en = Exponential trend, no season
more-ts-model-ea = Exponential trend, additive season
more-ts-model-em = Exponential trend, multiplicative season
more-ts-model-dn = Damped trend, no season
more-ts-model-da = Damped trend, additive season
more-ts-model-dm = Damped trend, multiplicative season
more-ts-level = Level
more-ts-trend = Trend
more-ts-season = Season
more-ts-trend-damping = Trend damping
more-ts-param-open = { $name } must be above 0 and below 1
more-ts-param-closed = { $name } must be from 0 to 1
more-ts-what-grid = the { $name } grid
more-ts-grid-all-or-none = give the start, end and step of { $what }, or none of them
more-ts-what-grid-start = the start of { $what }
more-ts-what-grid-end = the end of { $what }
more-ts-what-grid-step = the step of { $what }
more-ts-grid-open = { $what } must start and end above 0 and below 1
more-ts-grid-closed = { $what } must start and end from 0 to 1
more-ts-grid-order = { $what } must end at or above its start
more-ts-grid-step = the step of { $what } must be above 0 and at most its end less its start
more-ts-alpha-em = ALPHA must go above 0 in the exponential multiplicative model
more-ts-what-start-level = the start level
more-ts-what-start-trend = the start trend
more-ts-factor-count = give { $period } seasonal factors, one for each case of the period
more-ts-factors-positive = multiplicative seasonal factors must be above 0
more-ts-factors-form = the seasonal factors are numbers, or the name of one variable
more-ts-not-variable = { $name } is not a variable
more-ts-initial-factors = Initial seasonal factors
more-ts-factors-note = Empty: computed from the series. Else one number per case of the period, or a variable that holds them, such as one SEASON saved
more-ts-smoothing-parameters = Smoothing parameters
more-ts-parameters-note = The model uses only the parameters shown. A grid with empty fields takes its own range.
more-ts-start-level = Start level
more-ts-and-trend = and trend
more-ts-off-computed = Off: computed from the first cases
more-ts-apply-smoothing = Apply the previous exponential smoothing
more-ts-value = Value
more-ts-grid-from = Grid from
more-ts-to = to
more-ts-by = by

## ARIMA and autoregression

more-ts-constant-tset = As TSET says (at first included)
more-ts-constant-in = Included
more-ts-constant-out = Left out
more-ts-log-none = None
more-ts-log-10 = Base-10 log
more-ts-log-natural = Natural log
more-ts-forecast-exact = Exact, by the Kalman filter
more-ts-forecast-cls = Conditional least squares
more-ts-forecast-autoinit = Conditional least squares, first values fit themselves
more-ts-apply-no = No, a new model
more-ts-apply-model = Its model, estimated again
more-ts-apply-initial = Its estimates as starting values
more-ts-apply-fit = Its estimates as they are
more-ts-autoregressive = Autoregressive
more-ts-moving-average = Moving average
more-ts-seasonal-autoregressive = Seasonal autoregressive
more-ts-seasonal-moving-average = Seasonal moving average
more-ts-set-dependent = set the dependent series
more-ts-set-dependent-regressors = set the dependent series to go with the regressors
more-ts-dependent-and-regressor = { $name } is both the dependent series and a regressor
more-ts-at-most-1000 = { $what } must be at most 1000
more-ts-what-ar = the autoregressive order
more-ts-what-ma = the moving average order
more-ts-what-sar = the seasonal autoregressive order
more-ts-what-sma = the seasonal moving average order
more-ts-lags-range = the lags of { $keyword } must be whole numbers from 1 to 1000
more-ts-what-marquardt = the largest Marquardt constant
more-ts-what-ssq = the change in the sum of squares (%)
more-ts-what-pareps = the change in the estimates
more-ts-above-0-at-most = { $what } must be above 0 and at most { $most }
more-ts-above-0 = { $what } must be above 0
more-ts-dependent-series = Dependent series
more-ts-regressors = Regressors
more-ts-nonseasonal = Nonseasonal
more-ts-seasonal = Seasonal
more-ts-seasonal-period = Period of the seasonal part
more-ts-constant = Constant
more-ts-transform-dependent = Transform the dependent
more-ts-lags-to-fit = Lags to fit
more-ts-lags-note = Only these lags, separated by blanks; empty: every lag up to the order
more-ts-criteria = Criteria
more-ts-marquardt = Largest Marquardt constant
more-ts-stop-ssq = Stop when the sum of squares changes less than (%)
more-ts-stop-estimates = Stop when no estimate changes by
more-ts-criteria-note = Empty change or level: the TSET setting
more-ts-fitted-forecasts = Fitted values and forecasts
more-ts-apply-arima = Apply the previous ARIMA
more-ts-apply-note = What you set here replaces its settings; the rest is kept

## Time ranges

more-ts-forecast-note = Exponential smoothing and ARIMA forecast these cases. When they save variables, cases past the end of the file are added to hold the forecasts.
more-ts-use-note = The time series procedures that follow use only these cases; the others stay in the file unless you delete them.
more-ts-range-by = Give the range by
more-ts-case-numbers = Case numbers
more-ts-dates = Dates
more-ts-dates-need = Dates need date variables: Data > Define Dates
more-ts-start = Start
more-ts-end = End
more-ts-date-needs = A date needs its { $unit }; the parts after it may stay empty
more-ts-start-case = Start case
more-ts-end-case = End case
more-ts-predict-empty = Empty start: right after the historical period (USE). Empty end: the last case.
more-ts-use-empty = Empty start: the first case. Empty end: the last case. Both empty: every case.
more-ts-delete-outside = Delete the cases outside the range
more-ts-what-start-unit = the { $unit } of the start
more-ts-what-end-unit = the { $unit } of the end
more-ts-start-needs = the start needs the { $unit }
more-ts-end-needs = the end needs the { $unit }
more-ts-no-dates = the data has no date variables: define dates first
more-ts-end-before-start = the end comes before the start
more-ts-what-first-case = the first case
more-ts-what-last-case = the last case
more-ts-last-before-first = the last case comes before the first
more-ts-first-at-most = the first case must be at most { $cases }

## Sequence charts and case plots

more-ts-case-labels = Case labels
more-ts-case-labels-note = Empty: TSET ID, the date variables or the case numbers
more-ts-mark = Mark where this variable changes
more-ts-format = Format
more-ts-choices-depend = The choices depend on the number of series
more-ts-fill-left = Fill the area left of the line
more-ts-fill-under = Fill the area under the line
more-ts-reference-line = Reference line
more-ts-ref-none = None
more-ts-at-mean = At the mean
more-ts-at = At
more-ts-several-series = Several series
more-ts-join-none = Each series on its own
more-ts-join = Join the values of each case
more-ts-hilo = Only the highest and lowest of each case
more-ts-hilo-count = the highest and lowest are shown for two or three series
more-ts-what-reference = the reference value
more-ts-apply-chart = Apply the previous chart of this kind
