<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# CLEAR TRANSFORMATIONS

Undo the transformations and dictionary changes since the last data pass.

## Syntax

```text
CLEAR TRANSFORMATIONS.
```

The dataset goes back to how it was after the last command that read the data (a procedure, EXECUTE, SAVE, GET and the like) or the start of the run. PRINT, WRITE and XSAVE still waiting for the data never run. SET, SHOW, TITLE, ECHO, PRESERVE, OUTPUT and OMS commands leave them waiting, and so do the label, missing-value and document commands unless a waiting transformation makes a new variable; other commands run them first. Settings, titles and files stay as they are.

## Example

```text
CLEAR TRANSFORMATIONS.
```

`statscraft help CLEAR TRANSFORMATIONS` prints the same text in the terminal. [All commands](README.md)
