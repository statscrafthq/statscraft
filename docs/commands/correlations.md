<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# CORRELATIONS

Pearson correlations with significance and case counts.

## Syntax

```text
CORRELATIONS [/VARIABLES=]varlist [WITH varlist] [/varlist ...]
             [/PRINT=TWOTAIL | ONETAIL  SIG | NOSIG  FULL | LOWER | LNODIAG | NOMATRIX]
             [/STATISTICS=DESCRIPTIVES XPROD ALL] [/MISSING=PAIRWISE | LISTWISE [INCLUDE]]
             [/MATRIX=OUT(* | 'file' | dataset)]
             [/CI [METHOD=FISHER | EXACT] [BIAS=FALSE | TRUE] [CILEVEL=95]].
```

CI adds a lower and an upper limit for each pair. W is the sum of its case weights. A perfect correlation has no interval. CILEVEL sets the confidence percentage, strictly between 0 and 100.

FISHER (default) requires W \> 3. It uses a standard error of 1 / sqrt(W - 3) on the Fisher z scale.

BIAS=TRUE subtracts r / (2 (W - 1)) from z before computing the limits.

EXACT requires W \>= 3 and ignores BIAS. It finds the population correlations that put the observed r in opposite tails of its sampling distribution under bivariate normality. At 95% each tail holds 2.5% of the probability.

ONETAIL uses the entire tail probability for one limit. For positive r it computes the lower limit and sets the upper to 1. Otherwise it computes the upper limit and sets the lower to -1.

NOMATRIX with CI shows, instead of the matrix, a Confidence Intervals table with one row for each different pair of variables and the statistics of the matrix as its columns; without CI it is FULL.

MATRIX writes the last list without WITH as a matrix data file (ROWTYPE\_ MEAN, STDDEV, N and CORR, VARNAME\_; N is one record under LISTWISE, a record per variable under PAIRWISE unless every pair has the same count; one set per SPLIT FILE group); the tables are still shown, and with \* the file replaces the active dataset. When every list has WITH, nothing is written and a warning says so.

A list alone gives a square matrix, WITH a rectangular one (left variables in rows). NOSIG marks coefficients significant at 0.05 with \* and at 0.01 with \*\*. XPROD adds cross-products and covariances; DESCRIPTIVES a table of means, standard deviations and counts, each variable over all its valid cases, also under LISTWISE. PAIRWISE (default) uses the cases valid on both variables of a pair; LISTWISE the cases valid on every variable of every list. Weighted when a weight variable is set.

## Example

```text
GET FILE='survey.sav'.
CORRELATIONS /VARIABLES=age spend satisfaction.
CORRELATIONS /VARIABLES=age spend WITH satisfaction /PRINT=ONETAIL NOSIG.
CORRELATIONS /VARIABLES=age spend satisfaction /MISSING=LISTWISE /STATISTICS=DESCRIPTIVES.
```

The example reads the sample data file [survey.sav](../sample/survey.sav), an invented customer survey; save it in the folder you run the syntax from.

## Example output

### Correlations

|  |  | Age in years | Monthly spend in euros | Overall satisfaction with the service |
| --- | --- | --- | --- | --- |
| Age in years | Pearson Correlation | 1 | -0.14 | -0.14 |
|  | Sig. (2-tailed) |  | .021 | .017 |
|  | N | 300 | 284 | 277 |
| Monthly spend in euros | Pearson Correlation | -0.14 | 1 | -0.16 |
|  | Sig. (2-tailed) | .021 |  | .009 |
|  | N | 284 | 284 | 261 |
| Overall satisfaction with the service | Pearson Correlation | -0.14 | -0.16 | 1 |
|  | Sig. (2-tailed) | .017 | .009 |  |
|  | N | 277 | 261 | 277 |

`statscraft help CORRELATIONS` prints the same text in the terminal. [All commands](README.md)
