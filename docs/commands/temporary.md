<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# TEMPORARY

Make the changes that follow last only until the next procedure.

## Syntax

```text
TEMPORARY.
```

Transformations, labels, missing values, formats, SELECT IF, SAMPLE, N OF CASES, WEIGHT, FILTER and SPLIT FILE after it are undone once the following data pass (a procedure, EXECUTE or SAVE) is over, or at the end of the run. Variables that procedure adds stay. Until that pass, SORT CASES, ADD FILES, MATCH FILES, UPDATE with FILE=\*, CASESTOVARS, VARSTOCASES and STAR JOIN are errors, and scratch variables made before TEMPORARY are gone.

## Example

```text
TEMPORARY.
```

`statscraft help TEMPORARY` prints the same text in the terminal. [All commands](README.md)
