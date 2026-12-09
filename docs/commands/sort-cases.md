<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# SORT CASES

Sort the cases by the values of variables.

## Syntax

```text
SORT CASES [BY] varlist [(A | D)] [varlist [(A | D)] ...]
    [/OUTFILE='path' [INDEX=NO | YES] [SIZE=n]] [/PASSPROTECT PASSWORD=NONE].
```

A is ascending (the default), D descending; a direction covers the variables before it.

System-missing sorts lowest. Strings sort by character code: capitals before small letters, accented letters after z. Cases with equal keys keep their order. OUTFILE saves the sorted cases to a data file as SAVE would; INDEX and SIZE change nothing, with a warning, since the file has no index. Files are never encrypted, so a password is refused.

## Example

```text
GET FILE='survey.sav'.
SORT CASES BY spend (D).
LIST id region spend /CASES=FROM 1 TO 5.
SORT CASES BY region age_group (A) age (D).
```

The example reads the sample data file [survey.sav](../sample/survey.sav), an invented customer survey; save it in the folder you run the syntax from.

## Example output

### List

| id | region | spend |
| --- | --- | --- |
| 1 | 2 | 94.52 |
| 113 | 2 | 90.56 |
| 80 | 3 | 85.18 |
| 49 | 3 | 79.74 |
| 61 | 2 | 72.36 |

`statscraft help SORT CASES` prints the same text in the terminal. [All commands](README.md)
