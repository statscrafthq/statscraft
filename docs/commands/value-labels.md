<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# VALUE LABELS

Replace the value labels of variables.

## Syntax

```text
VALUE LABELS [=] varlist value 'label' [value 'label' ...] [/ varlist ...].
```

Values are numbers or quoted strings; a label may be joined from quoted pieces with +. A varlist with no labels removes its labels. Dates and times may be quoted using the variable's format.

A string value that exceeds the variable's width is shortened with a warning.

The two characters \\n in a label break it into lines where a table shows it, in its headers and row labels, and in chart axes and legends; titles show a space there. The label itself keeps them.

## Example

```text
VALUE LABELS gender 1 'Male' 2 'Female' / plan 'b' 'Basic' 'p' 'Premium'.
```

`statscraft help VALUE LABELS` prints the same text in the terminal. [All commands](README.md)
