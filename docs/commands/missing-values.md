<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# MISSING VALUES

Declare user-missing values.

## Syntax

```text
MISSING VALUES varlist (values) [[/] varlist (values) ...].
```

values: up to three values, or one range with at most one extra value.

range: low THRU high, LOWEST THRU high, low THRU HIGHEST (LO and HI also work).

Empty parentheses clear the missing values. ALL names every variable; with values they must all be numeric or all strings, and ALL () clears them all. A string missing value holds at most 8 bytes. A date or time may be quoted in the variable's format. Range ends may mix numbers and quoted dates or times.

## Example

```text
MISSING VALUES q1 q2 (98, 99) / income (LOWEST THRU -1, 999999) / plan ().
```

`statscraft help MISSING VALUES` prints the same text in the terminal. [All commands](README.md)
