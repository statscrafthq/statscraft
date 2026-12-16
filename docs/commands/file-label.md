<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# FILE LABEL

Set the label of the data file.

## Syntax

```text
FILE LABEL text.
```

The label can hold up to 64 UTF-8 bytes. Quoting is optional. When the label starts with a quote, text after the closing quote is ignored with a warning.

## Example

```text
FILE LABEL Survey wave 2, cleaned.
```

`statscraft help FILE LABEL` prints the same text in the terminal. [All commands](README.md)
