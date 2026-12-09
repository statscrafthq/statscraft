<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# VARIABLE LABELS

Set the labels of variables.

## Syntax

```text
VARIABLE LABELS var 'label' [[/] var 'label' ...].
```

A label replaces the variable's earlier one and is shown in place of the name in the output. An empty label ('') clears it. A label may be joined from quoted pieces with +. Naming a scratch variable (a name that starts with \#) is an error.

The two characters \\n in a label break it into lines where a table shows it, in its headers and row labels, and in chart axes and legends; titles show a space there. The label itself keeps them.

## Example

```text
VARIABLE LABELS spend 'Monthly bill in euros' / age_group 'Age band'.
```

`statscraft help VARIABLE LABELS` prints the same text in the terminal. [All commands](README.md)
