<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# DO IF

Start a block of transformations that run only where a condition holds.

## Syntax

```text
DO IF (condition).
```

Followed by the commands of the branch, then optional ELSE IF (condition). and ELSE. branches, then END IF. A branch may hold COMPUTE, IF, RECODE, COUNT, SAMPLE, VECTOR, DO REPEAT, BREAK, PRINT, PRINT SPACE, WRITE, XSAVE and nested DO IF and LOOP blocks, and in an input program also DATA LIST, KEYED DATA LIST, END CASE, END FILE, REREAD and REPEATING DATA; any other command there is an error.

For each case the first branch whose condition is true runs. After a missing condition no later branch runs for that case.

## Example

```text
DO IF (age < 18).
```

`statscraft help DO IF` prints the same text in the terminal. [All commands](README.md)
