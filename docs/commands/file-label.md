<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# FILE LABEL

Set the label of the data file.

## Syntax

```text
FILE LABEL text.
```

The text needs no quotes; a label that starts with a quote is read as a quoted string, and text after its closing quote is left out of the label, with a warning.

## Example

```text
FILE LABEL Survey wave 2, cleaned.
```

`statscraft help FILE LABEL` prints the same text in the terminal. [All commands](README.md)
