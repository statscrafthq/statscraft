<!-- Generated from the command table by crates/syntax/tests/command_docs.rs. Do not edit. -->

# SAVE

Write the active dataset to a data file.

## Syntax

```text
SAVE OUTFILE='path' | handle [/COMPRESSED | /UNCOMPRESSED | /ZCOMPRESSED] [/KEEP=varlist] [/DROP=varlist]
     [/RENAME=(old = new) ...] [/MAP] [/UNSELECTED[=RETAIN | DELETE]]
     [/PERMISSIONS=READONLY | WRITEABLE] [/VERSION[=3]]
     [/PASSPROTECT PASSWORD=NONE [ENCRYPTEDPW=NO | YES]].
```

KEEP, DROP and RENAME shape the saved file only; the active dataset stays as it is. MAP lists the variables of the file as the options before it leave them, each with its name in the active dataset; it may come as often as you like.

Every case is written unless the unselected option is set to delete, which honors the current case filter or time-series range. Giving the option alone retains every case.

Give UNSELECTED at most once.

COMPRESSED compresses case by case, ZCOMPRESSED in zlib blocks, UNCOMPRESSED not at all; without one a file named .zsav gets zlib blocks and any other the case by case form.

The permissions option applies when the completed file replaces its destination. Choose read-only to remove write access or writeable to enable writing by the owner. Replacing a read-only file requires the writeable setting and permission from the operating system.

The only file version is 3. Give 3 if VERSION is followed by an equals sign.

Files are saved without encryption.

## Example

```text
GET FILE='survey.sav'.
SAVE OUTFILE='survey_copy.sav'.
SAVE OUTFILE='satisfaction.sav' /KEEP=id region satisfaction /RENAME=(satisfaction = sat) /MAP.
```

The example reads the sample data file [survey.sav](../sample/survey.sav), an invented customer survey; save it in the folder you run the syntax from.

## Example output

### Variables in the file

| Name in the file | Variable |
| --- | --- |
| id | id |
| region | region |
| sat | satisfaction |

`statscraft help SAVE` prints the same text in the terminal. [All commands](README.md)
