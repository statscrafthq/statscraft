<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# IGRAPH

The older chart command: bars, lines, areas, pies, boxes, error bars, histograms and scatterplots built from variables placed on axes and legends.

## Syntax

```text
IGRAPH [/Y=VAR(var) | $COUNT | $PCT [TYPE=SCALE [(MIN=n MAX=n)] | CATEGORICAL] [TITLE='text']]
       [/X1=VAR(var) | $CASE [TYPE=...] [TITLE='text']] [/X2=VAR(var) [TYPE=...] [TITLE='text']]
       [/COLOR=VAR(var) [TYPE=...] [LEGEND=ON | OFF] [TITLE='text'] [CLUSTER | STACK]]
       [/STYLE=VAR(var) [LEGEND=ON | OFF] [TITLE='text'] [CLUSTER | STACK]] [/SIZE=VAR(var) ...]
       [/SUMMARYVAR=VAR(var) | $COUNT | $PCT] [/STACK=VAR(var)] [/PANEL VAR(var) [VAR(var) ...]]
       [/CATORDER VAR(var) ([ASCENDING | DESCENDING] [VALUE | LABEL | COUNT | OCCURRENCE]
           [OMITEMPTY | SHOWEMPTY])] [/POINTLABEL=VAR(var) [ALL | NONE]] [/CASELABEL=VAR(var)]
       [/COORDINATE=VERTICAL | HORIZONTAL | THREE] [/NORMALIZE] [/TITLE='text'] [/SUBTITLE='text']
       [/CAPTION='text'] [/VIEWNAME='text'] [/MISSING=[LISTWISE | VARIABLEWISE] [NOREPORT | REPORT]
           [EXCLUDE | INCLUDE]]
       /BAR [(function)] | /LINE [(function)] | /AREA [(function)] | /PIE [(function)]
       | /BOX [OUTLIERS=ON | OFF] [EXTREME=ON | OFF] | /ERRORBAR CI(level) | SD(n) | SE(n)
       | /HISTOGRAM [CUM] [CURVE=ON | OFF] | /SCATTER [/FITLINE METHOD=REGRESSION LINEAR
           | ORIGIN LINEAR | MEAN | NONE | LLR [(NORMAL | EPANECHNIKOV | UNIFORM)]
           [BANDWIDTH=FAST | CONSTRAINED] [X1MULTIPLIER=n] [X2MULTIPLIER=n] [INTERVAL[(level)]=[MEAN] [INDIVIDUAL]]
           [LINE=TOTAL MEFFECT] [SPIKE=ON | OFF]]
       [/REFLINE var value [LABEL=ON | OFF] [SPIKE=ON | OFF] [COLOR=ON | OFF] [STYLE=ON | OFF]]
       [/SPIKE X1 | Y | FLOOR | CORNER | ORIGIN | CENTROID].
```

function: MEAN MEDIAN MODE MINIMUM MAXIMUM SUM SUMAV SUMSQ STDDEV VARIANCE SEMEAN SKEW KURTOSIS SESKEW SEKURT FIRST LAST, PTILE(p), NLT NLE NEQ NGE NGT(x), PLT PLE PEQ PGE PGT(x), NIN PIN(low, high). A variable may also be written without VAR( ).

Each chart is drawn as GRAPH would draw it. BAR, LINE and AREA put the categories of X1 along the axis and a summary of Y on the other: the function given (MEAN when none is) of a Y variable, or the count or percentage of cases with Y=\$COUNT or \$PCT. A categorical COLOR or STYLE variable gives a series per category, clustered unless STACK is given; NORMALIZE then stacks to 100%.

X1=\$CASE draws a bar per case, named by the CASELABEL variable. A Y variable of TYPE=CATEGORICAL takes MODE only. ERRORBAR alone draws means of Y with bars of a confidence interval or of n standard deviations or errors; given with BAR or LINE it adds those bars to the means.

PIE takes its slices from the COLOR (or STYLE) categories, sized by SUMMARYVAR: \$COUNT (the default), \$PCT, or a variable with a function such as PIE (SUM). X1, Y and STACK variables give a separate pie per category, as PANEL does.

BOX draws Tukey boxes of Y per category of X1, side by side per COLOR category: hinges, median, whiskers to the furthest values within 1.5 box lengths, outliers beyond them and extremes beyond 3 box lengths, each marked by case number. OUTLIERS=OFF and EXTREME=OFF leave those marks out. HISTOGRAM bins X1 with automatic widths as GRAPH does; Y=\$PCT shows percentages, CUM running totals and CURVE=ON the normal curve.

SCATTER plots Y against X1, a group per COLOR or STYLE category; a scale X2 adds a third axis.

POINTLABEL with ALL labels the points. Each FITLINE adds a fit over all points (LINE=TOTAL) or one per group (MEFFECT). Fits use each plotted case once. REGRESSION fits a straight line, ORIGIN fixes its intercept at zero and MEAN draws a horizontal line at the mean of Y.

INTERVAL draws t bands for the mean by default or for single cases with INDIVIDUAL. The level ranges from 50 to 100 and defaults to 95. At 100 the fit remains without finite bands.

METHOD=LLR fits a local line at each grid position. The kernel is NORMAL unless you specify EPANECHNIKOV or UNIFORM. The bandwidth is 1.06 times the smaller of the sample standard deviation of x and its interquartile range divided by 1.34, times n to the power -1/5.

A zero interquartile range leaves the standard deviation. X1MULTIPLIER scales the result.

FAST selects a bandwidth per fit. CONSTRAINED uses all groups and panels in the split.

X2MULTIPLIER has no effect on a two-axis scatterplot and gives a warning.

FITLINE SPIKE=ON joins points to the fit at their x values.

REFLINE marks a value of Y on bar, line and area charts, or of X1 or Y on a scatterplot.

LABEL=ON shows the value label or the number. SPIKE=ON connects scatter points to the line.

The last REFLINE and the last SPIKE subcommand apply. SPIKE joins scatter points to an axis (X1 or FLOOR, Y), the lower left corner (CORNER), zero on both axes (ORIGIN) or the center of each group (CENTROID). TOTAL and MEFFECT after CENTROID have no effect. Reference lines need a matching scale, so they cannot accompany NORMALIZE. Fits and spikes need two axes.

A variable takes its TYPE from its measurement level when none is given. A scale COLOR variable only colors the elements, so it is ignored. CATORDER sorts the categories of a variable by value (the default), label, weighted count or first case. PANEL repeats the chart for each combination of the panel categories. TITLE, SUBTITLE and CAPTION go above and below the chart (a \\n inside becomes a space); VIEWNAME names it in the outline. X1 and Y TITLE name the axes, MAX sets the top of the axis. A case missing on a variable of the chart is left out; MISSING works as in GRAPH. With SPLIT FILE each group gets a chart.

Keywords that only change the look (CHARTLOOK, the LENGTH subcommands, EFFECT, SIZE, KEY=OFF, LEGEND=OFF, MIN, label, baseline, whisker, cap and line style settings, JITTER, SHOWEMPTY, FORMAT and REFLINE COLOR or STYLE) give a warning. X1INTERVAL NUM or WIDTH and X1START are read and ignored with a warning of their own: the bins are chosen as for FREQUENCIES.

The command rejects X2 outside a scatterplot, CUM with CURVE=ON and a mix of elements other than those above.

## Example

```text
IGRAPH /X1=VAR(store) TYPE=CATEGORICAL /Y=VAR(basket) TYPE=SCALE /COLOR=VAR(daypart) /BAR (MEAN).
```

`statscraft help IGRAPH` prints the same text in the terminal. [All commands](README.md)
