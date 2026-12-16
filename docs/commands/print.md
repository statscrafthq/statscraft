<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# PRINT

Show the values of variables for every case, as lines of text.

## Syntax

```text
PRINT [OUTFILE='path'] [ENCODING='name'] [BOM=YES | NO] [RECORDS=n] [TABLE | NOTABLE]
      /[line] item [item ...] [/[line] ...].
```

item: varlist, varlist first-last \[(type\[,decimals\])\], varlist (format list), 'text' \[column\], or \* to end the variables a format applies to. Format list: formats such as F8.2, n(...) repeats, Tn goes to column n, nX skips n columns. With one format shared by a variable list, absolute tabs apply once and relative skips repeat for each variable. System variables can appear in the list.

A transformation: the lines appear when the data are next read, case by case, one line per slash. A variable in its own print format is followed by a blank; one with a given format or columns is not. System-missing shows as a period. OUTFILE writes the lines to a file, each starting with a blank (the carriage control), replaced on each data pass.

TABLE shows where each variable goes. Named UTF encodings get a byte order mark unless disabled. Default UTF-8 gets a mark only when explicitly requested. Commands sharing a file must agree on its encoding and any explicit BOM choice. Conflicts stop the data pass before writing.

## Example

```text
PRINT /id * name (A10) score (F6.2).
```

`statscraft help PRINT` prints the same text in the terminal. [All commands](README.md)
