<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# XSAVE

Write the cases to a data file as the next data pass reads them.

## Syntax

```text
XSAVE OUTFILE='path' | handle [/KEEP=varlist] [/DROP=varlist] [/RENAME=(old = new) ...]
      [/MAP] [/COMPRESSED | /UNCOMPRESSED | /ZCOMPRESSED] [/PERMISSIONS=READONLY | WRITEABLE].
```

A transformation: the file holds the cases as they reach XSAVE in the next procedure or EXECUTE (or the end of the run), with the variables of that moment, scratch variables left out. KEEP, DROP and RENAME as on SAVE. MAP lists the saved variables. Each file can be the destination of only one XSAVE per data pass. The first check includes commands in branches that receive no cases. Use XSAVE outside DO REPEAT blocks.

Syntax checking compares identical destinations and known aliases without writing. Some aliases between new output paths can only be detected when XSAVE runs.

Execution stops before writing any output for the pass if the first check cannot verify that destinations are distinct. Use separate directories or, on Unix, a directory that allows a private temporary subdirectory for this check.

After queued text output is written, XSAVE rechecks the files it will write. A branch that receives no cases writes no file. Some filesystems give new files short names. If a previously absent XSAVE destination appears during writing, XSAVE stops before replacing it and leaves earlier outputs on disk.

Compression as on SAVE.

## Example

```text
XSAVE OUTFILE='wave2.sav' /DROP=tmp1 TO tmp5.
```

`statscraft help XSAVE` prints the same text in the terminal. [All commands](README.md)
