* SAVE accepts VERSION=3, permissions, and an explicit choice to save without encryption. Permission changes take effect when the data file is replaced.
* SORT CASES can save the sorted cases and reports any loss of document spacing during the save.
* APPLY DICTIONARY can create named targets from one source variable. DISPLAY keeps regular variable positions independent of scratch variables.
* Value labels and missing values accept dates and times as quoted text. Oversize string values for labels are shortened with a warning.
* File reads accept documented password and lock settings for local unencrypted data and warn when the settings have no effect. Unsupported SAVE TRANSLATE options explain which export capability they require.
* FILE LABEL and ADD DOCUMENT check text lengths at the command. FILE LABEL warns when it discards text after a quoted label.
* Small table results display more digits when needed. Excel writes the original numbers with the matching display precision.
* PRINT and WRITE handle system variables, early column skips, and shared formats with relative spacing. WRITE adds a Unicode byte order mark by default, and DATA LIST skips a leading UTF-8 mark.
* An error writing a file at END MATRIX points to the statement that requested the file.
* SAVE requires a version number after an explicit equals sign.
* MISSING VALUES accepts a mix of numeric and quoted date or time endpoints.
* Shared PRINT and WRITE formats apply absolute tabs once and repeat relative skips. Commands that share a text file must agree on an explicit byte order mark.
* Stopped runs keep completed tables and report data files already written. A stopped Excel export uses a free destination and includes a Run stopped sheet.
* A failed SORT CASES file write preserves the case order, split and USE setting from the completed data pass.
