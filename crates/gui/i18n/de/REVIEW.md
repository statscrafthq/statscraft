# German: review sheet for the window

Statscraft is a statistics program. Its window (menus, buttons, dialogs, messages) can be shown in this language. This sheet lists about 150 of the messages people see first, so a reader who knows the language can judge the wording without reading all 5,900.

## How to read it

- Each row is one message: the English text, then the translation now in the window. Put a better wording in the last column, or leave it empty when it reads well. Notes on tone, length or a term are welcome in the same column.
- The terms used throughout are in [GLOSSARY.md](GLOSSARY.md). A term you would change there changes everywhere, so a note on a glossary row is worth more than one on a single message.
- `{ $name }` and similar marks are filled in by the program (a file name, a number, a variable); leave them as they are, in the position that reads best.
- Not translated by design: the command keywords (FREQUENCIES, CTABLES and so on), the name Statscraft, file extensions and key names such as Ctrl+C. The command line and the text AI agents read stay in English.
- Buttons and menu items sit in narrow spaces: a shorter term is better when two are equally correct.

## Messages

### Menus

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 1 | `menu-file` | File | Datei | |
| 2 | `menu-open-data` | Open data... | Daten öffnen... | |
| 3 | `menu-save-data` | Save data | Daten speichern | |
| 4 | `menu-save-data-as` | Save data as... | Daten speichern unter... | |
| 5 | `menu-export-data` | Export data... | Daten exportieren... | |
| 6 | `menu-export` | Export... | Exportieren... | |
| 7 | `menu-close` | Close | Schließen | |
| 8 | `menu-exit` | Exit | Beenden | |
| 9 | `menu-edit` | Edit | Bearbeiten | |
| 10 | `menu-find` | Find... | Suchen... | |
| 11 | `menu-replace` | Replace... | Ersetzen... | |
| 12 | `menu-settings` | Settings... | Einstellungen... | |
| 13 | `menu-data` | Data | Daten | |
| 14 | `menu-sort-cases` | Sort Cases... | Fälle sortieren... | |
| 15 | `menu-select-cases` | Select Cases... | Fälle auswählen... | |
| 16 | `menu-weight-cases` | Weight Cases... | Fälle gewichten... | |
| 17 | `menu-aggregate` | Aggregate... | Aggregieren... | |
| 18 | `menu-merge-files` | Merge Files | Dateien zusammenführen | |
| 19 | `menu-analyze` | Analyze | Analysieren | |
| 20 | `menu-descriptive-statistics` | Descriptive Statistics | Deskriptive Statistik | |
| 21 | `menu-frequencies` | Frequencies... | Häufigkeiten... | |
| 22 | `menu-descriptives` | Descriptives... | Deskriptive Statistiken... | |
| 23 | `menu-explore` | Explore... | Explorative Datenanalyse... | |
| 24 | `menu-crosstabs` | Crosstabs... | Kreuztabellen... | |
| 25 | `menu-custom-tables` | Custom Tables... | Benutzerdefinierte Tabellen... | |
| 26 | `menu-compare-means` | Compare Means | Mittelwerte vergleichen | |
| 27 | `menu-means` | Means... | Mittelwerte... | |
| 28 | `menu-one-sample-t-test` | One-Sample T Test... | T-Test bei einer Stichprobe... | |
| 29 | `menu-independent-samples-t-test` | Independent-Samples T Test... | T-Test bei unabhängigen Stichproben... | |
| 30 | `menu-paired-samples-t-test` | Paired-Samples T Test... | T-Test bei gepaarten Stichproben... | |
| 31 | `menu-one-way-anova` | One-Way ANOVA... | Einfaktorielle ANOVA... | |
| 32 | `menu-correlate` | Correlate | Korrelation | |
| 33 | `menu-bivariate` | Bivariate... | Bivariat... | |
| 34 | `menu-regression` | Regression | Regression | |
| 35 | `menu-binary-logistic` | Binary Logistic... | Binär logistisch... | |
| 36 | `menu-classify` | Classify | Klassifizieren | |
| 37 | `menu-factor` | Factor... | Faktorenanalyse... | |
| 38 | `menu-reliability-analysis` | Reliability Analysis... | Reliabilitätsanalyse... | |
| 39 | `menu-nonparametric-tests` | Nonparametric Tests | Nichtparametrische Tests | |
| 40 | `menu-graphs` | Graphs | Diagramme | |
| 41 | `menu-chart-builder` | Chart Builder... | Diagrammerstellung... | |
| 42 | `menu-transform` | Transform | Transformieren | |
| 43 | `menu-compute-variable` | Compute Variable... | Variable berechnen... | |
| 44 | `menu-recode` | Recode... | Umkodieren... | |
| 45 | `menu-window` | Window | Fenster | |
| 46 | `menu-help` | Help | Hilfe | |

### Window, status bar and grids

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 47 | `button-ok` | OK | OK | |
| 48 | `button-paste` | Paste | Einfügen | |
| 49 | `button-reset` | Reset | Zurücksetzen | |
| 50 | `button-cancel` | Cancel | Abbrechen | |
| 51 | `button-close` | Close | Schließen | |
| 52 | `button-save` | Save | Speichern | |
| 53 | `button-dont-save` | Don't save | Nicht speichern | |
| 54 | `dialog-syntax` | Syntax | Syntax | |
| 55 | `filter-data-file` | Data file | Datendatei | |
| 56 | `filter-compressed-data-file` | Compressed data file | Komprimierte Datendatei | |
| 57 | `filter-excel-workbook` | Excel workbook | Excel-Arbeitsmappe | |
| 58 | `filter-web-page` | Web page | Webseite | |
| 59 | `filter-pdf-document` | PDF document | PDF-Dokument | |
| 60 | `filter-png-image` | PNG image | PNG-Bild | |
| 61 | `filter-svg-image` | SVG image | SVG-Bild | |
| 62 | `window-data` | Data | Daten | |
| 63 | `window-untitled` | Untitled | Unbenannt | |
| 64 | `window-drop-files` | Drop data, workbook, text, .sps or .scout files to open them | Daten-, Arbeitsmappen-, Text-, .sps- oder .scout-Dateien hierher ziehen, um sie zu öffnen | |
| 65 | `window-one-data-one-syntax` | one data file and one syntax file open at a time | Es kann jeweils eine Datendatei und eine Syntaxdatei geöffnet sein | |
| 66 | `window-opens` | Statscraft opens .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps and .scout files | Statscraft öffnet .sav-, .zsav-, .xlsx-, .xlsm-, .xls-, .csv-, .txt-, .tab-, .dat-, .sps- und .scout-Dateien | |
| 67 | `status-ready` | Ready | Bereit | |
| 68 | `status-chart-no-picture` | this kind of chart has no picture yet | Für diese Diagrammart gibt es noch kein Bild | |
| 69 | `status-wait-to-delete-output` | wait until the run ends to delete output | Ausgabe kann erst nach Ende des Laufs gelöscht werden | |
| 70 | `status-wait-for-new-data` | wait until the run ends to start new data | Neue Daten können erst nach Ende des Laufs begonnen werden | |

### Data View and Variable View

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 71 | `data-wait-for-run` | wait for the running command to finish | Warten Sie, bis der laufende Befehl beendet ist | |
| 72 | `data-no-cases` | no cases | keine Fälle | |
| 73 | `data-one-case-at-a-time` | one case at a time | jeweils ein Fall | |
| 74 | `data-copy` | Copy | Kopieren | |
| 75 | `data-paste` | Paste | Einfügen | |
| 76 | `data-delete-case` | Delete case | Fall löschen | |
| 77 | `data-edit` | Edit | Bearbeiten | |
| 78 | `data-sort-ascending` | Sort ascending | Aufsteigend sortieren | |
| 79 | `data-sort-descending` | Sort descending | Absteigend sortieren | |
| 80 | `data-sort-ascending-these` | Sort ascending by these | Aufsteigend nach diesen sortieren | |
| 81 | `data-sort-descending-these` | Sort descending by these | Absteigend nach diesen sortieren | |
| 82 | `data-descriptives` | Descriptives | Deskriptive Statistiken | |
| 83 | `data-string-no-mean` | a string variable has no mean | eine Stringvariable hat keinen Mittelwert | |
| 84 | `data-strings-no-mean` | string variables have no mean | Stringvariablen haben keinen Mittelwert | |
| 85 | `data-frequencies` | Frequencies | Häufigkeiten | |
| 86 | `data-rename` | Rename | Umbenennen | |
| 87 | `data-insert-variable-before` | Insert variable before | Variable davor einfügen | |
| 88 | `data-delete-variable` | Delete variable | Variable löschen | |
| 89 | `data-delete-variables` | Delete variables | Variablen löschen | |
| 90 | `data-clear-value` | Clear value | Wert löschen | |

### Output

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 91 | `output-none-yet` | No output yet | Noch keine Ausgabe | |
| 92 | `output-copy` | Copy | Kopieren | |
| 93 | `output-copy-hint` | Copy the selected tables with their layout (Ctrl+C) | Die ausgewählten Tabellen mit ihrem Layout kopieren (Ctrl+C) | |
| 94 | `output-copy-as-text` | Copy as text | Als Text kopieren | |
| 95 | `output-copy-as-text-hint` | Tab-separated text, for a spreadsheet | Durch Tabulatoren getrennter Text, für eine Tabellenkalkulation | |
| 96 | `output-delete` | Delete | Löschen | |
| 97 | `output-delete-hint` | Delete the selected tables (Delete) | Die ausgewählten Tabellen löschen (Entf) | |
| 98 | `output-export-hint` | Export the selected tables | Die ausgewählten Tabellen exportieren | |
| 99 | `output-select-all` | Select all | Alles auswählen | |
| 100 | `output-clear` | Clear output | Ausgabe leeren | |
| 101 | `output-show-element` | Show in the output; Edit > Settings shows or hides whole kinds | In der Ausgabe anzeigen; Bearbeiten > Einstellungen blendet ganze Arten ein oder aus | |
| 102 | `output-heading` | Heading | Überschrift | |
| 103 | `output-title` | Title | Titel | |
| 104 | `output-notes` | Notes | Anmerkungen | |

### Settings

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 105 | `settings-title` | Settings | Einstellungen | |
| 106 | `settings-language` | Language | Sprache | |
| 107 | `settings-editor` | Editor | Editor | |
| 108 | `settings-grids-and-output` | Grids and output | Tabellen und Ausgabe | |
| 109 | `settings-updates` | Updates | Updates | |
| 110 | `settings-ai-agents` | AI agents | KI-Agenten | |
| 111 | `settings-plugins` | Plugins | Plugins | |
| 112 | `settings-window-language` | Language of the window | Sprache des Fensters | |
| 113 | `settings-language-system` | System | System | |
| 114 | `settings-language-note` | The menus and the window change at once. System follows the language of this computer, else English. Syntax keywords, the command line and the contents of output tables stay in English. | Die Menüs und das Fenster wechseln sofort. System übernimmt die Sprache dieses Computers, sonst Englisch. Syntaxschlüsselwörter, die Befehlszeile und der Inhalt der Ausgabetabellen bleiben englisch. | |
| 115 | `settings-syntax-colors` | Syntax colors | Syntaxfarben | |
| 116 | `settings-wrap` | Wrap long lines | Lange Zeilen umbrechen | |

### Syntax editor

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 117 | `syntax-run-all` | Run all | Alles ausführen | |
| 118 | `syntax-run-selection` | Run selection | Auswahl ausführen | |
| 119 | `syntax-active` | Active | Aktiv | |
| 120 | `syntax-find` | Find | Suchen | |
| 121 | `syntax-match-case` | Match case | Groß-/Kleinschreibung | |
| 122 | `syntax-whole-word` | Whole word | Ganzes Wort | |

### Dialogs: variable picker, Frequencies, Descriptives, Explore, Crosstabs

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 123 | `core-variables` | Variables | Variablen | |
| 124 | `core-filter-hint` | Filter | Filter | |
| 125 | `core-mr-sets` | Multiple response sets | Mehrfachantwortensets | |
| 126 | `core-add` | Add | Hinzufügen | |
| 127 | `core-empty` | empty | leer | |
| 128 | `core-set` | Set | Zuweisen | |
| 129 | `core-dependent-variables` | Dependent variables | Abhängige Variablen | |
| 130 | `core-group-by-controls` | Group by (control variables) | Gruppieren nach (Kontrollvariablen) | |
| 131 | `core-statistics` | Statistics | Statistiken | |
| 132 | `core-percent-of-cases` | Percent of cases | Prozent der Fälle | |
| 133 | `core-percent-of-sum-within` | Percent of sum, within | Prozent der Summe, innerhalb von | |
| 134 | `core-a-control-variable` | a control variable | Kontrollvariable | |
| 135 | `core-anova-eta` | Analysis of variance and eta (Layer 1) | Varianzanalyse und Eta (Schicht 1) | |
| 136 | `core-linearity` | Test for linearity | Test auf Linearität | |
| 137 | `core-show-frequency-tables` | Display frequency tables | Häufigkeitstabellen anzeigen | |
| 138 | `core-order-rows-by` | Order rows by | Zeilen ordnen nach | |
| 139 | `core-leave-out-tables-over` | Leave out tables with more values than | Tabellen mit mehr Werten auslassen als | |
| 140 | `core-percentile-values` | Percentile values | Perzentilwerte | |
| 141 | `core-quartiles` | Quartiles | Quartile | |
| 142 | `core-cut-points` | Cut points for equal groups: | Trennwerte für gleich große Gruppen: | |
| 143 | `core-percentiles-field` | Percentiles: | Perzentile: | |
| 144 | `core-display-order` | Display order | Anzeigereihenfolge | |
| 145 | `core-listwise` | Leave out a case missing on any listed variable | Fälle mit fehlendem Wert in einer der gelisteten Variablen auslassen | |
| 146 | `core-save-z-scores` | Save z-scores as new variables | z-Werte als neue Variablen speichern | |
| 147 | `core-factors-each` | Factors (each on its own) | Faktoren (jeder für sich) | |
| 148 | `core-label-cases-by` | Label cases by | Fälle beschriften nach | |
| 149 | `core-descriptives-interval` | Descriptives, mean interval at | Deskriptive Statistiken, Intervall des Mittelwerts bei | |
| 150 | `core-m-estimators` | M-estimators (Huber, Tukey, Hampel, Andrews) | M-Schätzer (Huber, Tukey, Hampel, Andrews) | |
| 151 | `core-extreme-values` | Five highest and lowest values | Fünf höchste und niedrigste Werte | |
| 152 | `core-explore-percentiles` | Percentiles 5 to 95, with Tukey's hinges | Perzentile 5 bis 95, mit Tukeys Hinges | |
| 153 | `core-normality-tests` | Tests of normality (Kolmogorov-Smirnov, Shapiro-Wilk) | Tests auf Normalverteilung (Kolmogorov-Smirnov, Shapiro-Wilk) | |
| 154 | `core-rows` | Rows | Zeilen | |
| 155 | `core-columns` | Columns | Spalten | |
| 156 | `core-layers` | Layers | Schichten | |

### Messages that put a phrase into a sentence

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 157 | `core-whole-number` | { $what } must be a whole number of at least { $least } | { $what }: ganze Zahl von mindestens { $least } erforderlich | |
| 158 | `core-cannot-name` | { $name } cannot name { $what } | { $what }: { $name } ist als Name nicht möglich | |
| 159 | `core-percent-range` | { $what } must be above 0 and at most 100 | { $what }: Wert größer als 0 und höchstens 100 erforderlich | |
| 160 | `core-zero-or-more` | { $what } must be 0 or more | { $what }: 0 oder mehr erforderlich | |
| 161 | `core-add-variable-to` | add at least one variable to { $what } | { $what }: mindestens eine Variable hinzufügen | |
