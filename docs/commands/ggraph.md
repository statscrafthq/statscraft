<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# GGRAPH

Draw bars, lines, areas, points, pies and histograms from a graph dataset and a GPL program.

## Syntax

```text
GGRAPH /GRAPHDATASET NAME="name" [DATASET=* | name] VARIABLES=item ... [TRANSFORM=NO | VARSTOCASES(SUMMARY="n" INDEX="n" [HIGH="n" LOW="n"])]
              [MISSING=LISTWISE | VARIABLEWISE] [REPORTMISSING=NO | YES] [CASELIMIT=n]
              [DATAFILTER=var(VALUES=value ... | ALL [UNLABELED=INCLUDE | EXCLUDE]) ...]
       /GRAPHSPEC SOURCE=INLINE | GPLFILE("file") [LABEL="text"].
```

BEGIN GPL chart program END GPL.

item: a variable (ALL and TO allowed) with an optional \[NAME="new" LEVEL=SCALE \| NOMINAL \| ORDINAL\], a multiple response set (\$name with optional \[NAME="new"\]), or a function with an optional \[NAME="new"\]: COUNT(), RESPONSES(\[DUP \| NODUP\]), MINIMUM MAXIMUM VALIDN SUM MEAN STDDEV VARIANCE MEDIAN GMEDIAN MODE (var), PTILE GPTILE PLT PGT NLT NGT NLE PLE NEQ PEQ NGE PGE (var, x), PIN NIN (var, low, high), CASEVALUE(var). The interval functions MEANCI MEDIANCI (var, level), MEANSD MEANSE (var, k) and COUNTCI(level) give a value and the two ends of its interval, as the error bars of GRAPH compute them: a level runs from 50 up to but below 100, k is a whole number above 0, and the ends are columns named like the function with \_HIGH and \_LOW added; \[NAME="v" HIGH="h" LOW="l"\] renames them. Keywords are written in full. A function makes one row per combination of the other variables' values; its column is called by its name and arguments joined with underscores (MEAN\_price, PTILE\_price\_90) unless NAME renames it. Without a function every active case with a positive weight is a row, and \$CASENUM numbers the cases. Weights count in every function.

DATASET=\* or the active dataset's name uses the current case selection and split. A chart whose sources all use other open datasets is drawn once with those datasets' own weights, including their zero-weight rows.

A response set needs an aggregation. The same case contributes to each combination of categories it answers. RESPONSES() counts dichotomy responses or unduplicated category responses. Use RESPONSES(DUP) to count repetitions within category sets. COUNTCI uses the weight across all combinations of responses before CASELIMIT.

GMEDIAN and GPTILE take each value as the midpoint of its interval and interpolate on the cumulative weights; a percentile below the first midpoint or above the last is missing.

LISTWISE drops a case missing on any listed variable; VARIABLEWISE drops it only from the functions of the variable it misses. REPORTMISSING=YES turns user-missing values of variables that are not at the scale level into categories of their own. VARSTOCASES makes a row of each function, numbered in the INDEX column with the value in the SUMMARY column, and the ends of an interval function in the HIGH and LOW columns (\#HIGH and \#LOW unless named; missing for a function without an interval).

DATAFILTER keeps the listed values and, with UNLABELED=INCLUDE, values without labels. Use each filter variable once per graph dataset. Quote ALL to match that literal text. With VALUES=ALL, INCLUDE selects values without labels and EXCLUDE selects values with labels. Missing-data settings still apply after filtering. CASELIMIT keeps the first n rows.

Each INLINE specification takes the next BEGIN GPL block after the command. GPLFILE reads its program from a file, and both sources can be used in one command. In the chart program: SOURCE: s=userSource(id("name")); DATA: x=col(source(s), name("column") \[, unit.category()\]); GUIDE: axis(dim(1 \| 2), label("text") \| null()), legend(aesthetic(...), label("text")), text.title, text.subtitle, text.footnote(label("text")); SCALE: linear(dim(2), include(0), max(n)), cat(dim(n) \| aesthetic(...), include("value", ...)), which adds categories; COORD: rect(dim(1,2), cluster(3)) clusters, transpose() lays bars across, polar.theta() makes a pie; ELEMENT: interval, interval.dodge, interval.stack, line, area, area.stack or point with position(x\*y) or position(x\*y\*z) with cluster, and color(variable) for a series per category or color("name") to name the series. Several rows on one point need summary.count, mean, sum, median, mode, min, max or percent around the position; position(summary.count(bin.rect(x))) is a histogram and line(position(density.normal(x))) adds its normal curve. point over two scale variables is a scatterplot. interval(position(region.spread.range(x\*(low+high)))), with shape(shape.ibeam) allowed, adds error bars around the values of the other element over the same categories. Other statements and settings give a warning and are skipped.

## Example

```text
GGRAPH /GRAPHDATASET NAME="sales" VARIABLES=store daypart MEAN(basket)
  /GRAPHSPEC SOURCE=INLINE.
BEGIN GPL
SOURCE: s=userSource(id("sales"))
DATA: store=col(source(s), name("store"), unit.category())
DATA: daypart=col(source(s), name("daypart"), unit.category())
DATA: basket=col(source(s), name("MEAN_basket"))
GUIDE: axis(dim(2), label("Average basket"))
ELEMENT: interval.stack(position(store*basket), color(daypart))
END GPL.
```

`statscraft help GGRAPH` prints the same text in the terminal. [All commands](README.md)
