<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# GGRAPH

A chart from a graph dataset and a chart program in BEGIN GPL: bars (clustered, stacked), lines, areas, points, a pie or a histogram.

## Syntax

```text
GGRAPH /GRAPHDATASET NAME="name" [DATASET=name | *] VARIABLES=item ... [TRANSFORM=NO | VARSTOCASES(SUMMARY="n" INDEX="n" [HIGH="n" LOW="n"])]
              [MISSING=LISTWISE | VARIABLEWISE] [REPORTMISSING=NO | YES] [CASELIMIT=n]
              [DATAFILTER=var(VALUES=value ... | ALL [UNLABELED=INCLUDE | EXCLUDE]) ...]
       /GRAPHSPEC SOURCE=INLINE | GPLFILE("file") [LABEL="text"].
```

BEGIN GPL chart program END GPL.

item: a variable (ALL and TO allowed) with an optional \[NAME="new" LEVEL=SCALE \| NOMINAL \| ORDINAL\], a multiple response set \$name with an optional \[NAME="new"\], or a function with an optional \[NAME="new"\]: COUNT(), MINIMUM MAXIMUM VALIDN SUM MEAN STDDEV VARIANCE MEDIAN GMEDIAN MODE (var), PTILE GPTILE PLT PGT NLT NGT NLE PLE NEQ PEQ NGE PGE (var, x), PIN NIN (var, low, high), CASEVALUE(var). The interval functions MEANCI MEDIANCI (var, level), MEANSD MEANSE (var, k) and COUNTCI(level) give a value and the two ends of its interval, as the error bars of GRAPH compute them: a level runs from 50 up to but below 100, k is a whole number above 0, and the ends are columns named like the function with \_HIGH and \_LOW added; \[NAME="v" HIGH="h" LOW="l"\] renames them. Keywords are written in full. A function makes one row per combination of the other variables' values; its column is called by its name and arguments joined with underscores (MEAN\_price, PTILE\_price\_90) unless NAME renames it. Without a function every case with a positive weight is a row, and \$CASENUM numbers them. Weights count in every function.

GMEDIAN and GPTILE take each value as the midpoint of its interval and interpolate on the cumulative weights; a percentile below the first midpoint or above the last is missing.

LISTWISE drops a case missing on any listed variable; VARIABLEWISE drops it only from the functions of the variable it misses. REPORTMISSING=YES turns user-missing values of variables that are not at the scale level into categories of their own. VARSTOCASES makes a row of each function, numbered in the INDEX column with the value in the SUMMARY column, and the ends of an interval function in the HIGH and LOW columns (\#HIGH and \#LOW unless named; missing for a function without an interval).

CASELIMIT keeps the first n rows.

A multiple response set (from MRSETS) is a category column named after it, \$ included: the variables of a dichotomy set that hold its counted value, or the values of a category set (labelled by the first of its variables that labels the value). A case falls in each of its categories, or in none; COUNT and the other functions take it once in each. RESPONSES() counts the responses of a dichotomy set; for a category set RESPONSES(DUP) counts a value that two variables of a case give twice, RESPONSES(NODUP) or RESPONSES() once. A set needs a function other than CASEVALUE.

DATAFILTER keeps the cases whose value of each named variable is listed in VALUES (text as words or in quotes; the text ALL in quotes). A value not listed stays when it has no value label, unless UNLABELED=EXCLUDE. VALUES=ALL keeps the values without a label, or with UNLABELED=EXCLUDE those with one. A system-missing value passes; the missing-value rules decide about it.

DATASET=name takes the cases of another open dataset as they are: FILTER, USE, SPLIT FILE, pending transformations and dropping cases whose weight is 0 or less apply to the active dataset only (\*).

Each GRAPHSPEC with SOURCE=INLINE takes the next BEGIN GPL block; both stand right after the command. GPLFILE reads the chart program from a file instead. In the chart program: SOURCE: s=userSource(id("name")); DATA: x=col(source(s), name("column") \[, unit.category()\]); GUIDE: axis(dim(1 \| 2), label("text") \| null()), legend(aesthetic(...), label("text")), text.title, text.subtitle, text.footnote(label("text")); SCALE: linear(dim(2), include(0), max(n)), cat(dim(n) \| aesthetic(...), include("value", ...)), which adds categories; COORD: rect(dim(1,2), cluster(3)) clusters, transpose() lays bars across, polar.theta() makes a pie; ELEMENT: interval, interval.dodge, interval.stack, line, area, area.stack or point with position(x\*y) or position(x\*y\*z) with cluster, and color(variable) for a series per category or color("name") to name the series. Several rows on one point need summary.count, mean, sum, median, mode, min, max or percent around the position; position(summary.count(bin.rect(x))) is a histogram and line(position(density.normal(x))) adds its normal curve. point over two scale variables is a scatterplot. interval(position(region.spread.range(x\*(low+high)))), with shape(shape.ibeam) allowed, adds error bars around the values of the other element over the same categories. Other statements and settings give a warning and are skipped.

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
