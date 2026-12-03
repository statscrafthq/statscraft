# French: review sheet for the window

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
| 1 | `menu-file` | File | Fichier | |
| 2 | `menu-open-data` | Open data... | Ouvrir des données... | |
| 3 | `menu-save-data` | Save data | Enregistrer les données | |
| 4 | `menu-save-data-as` | Save data as... | Enregistrer les données sous... | |
| 5 | `menu-export-data` | Export data... | Exporter les données... | |
| 6 | `menu-export` | Export... | Exporter... | |
| 7 | `menu-close` | Close | Fermer | |
| 8 | `menu-exit` | Exit | Quitter | |
| 9 | `menu-edit` | Edit | Édition | |
| 10 | `menu-find` | Find... | Rechercher... | |
| 11 | `menu-replace` | Replace... | Remplacer... | |
| 12 | `menu-settings` | Settings... | Paramètres... | |
| 13 | `menu-data` | Data | Données | |
| 14 | `menu-sort-cases` | Sort Cases... | Trier les observations... | |
| 15 | `menu-select-cases` | Select Cases... | Sélectionner des observations... | |
| 16 | `menu-weight-cases` | Weight Cases... | Pondérer les observations... | |
| 17 | `menu-aggregate` | Aggregate... | Agréger... | |
| 18 | `menu-merge-files` | Merge Files | Fusionner des fichiers | |
| 19 | `menu-analyze` | Analyze | Analyse | |
| 20 | `menu-descriptive-statistics` | Descriptive Statistics | Statistiques descriptives | |
| 21 | `menu-frequencies` | Frequencies... | Fréquences... | |
| 22 | `menu-descriptives` | Descriptives... | Descriptives... | |
| 23 | `menu-explore` | Explore... | Explorer... | |
| 24 | `menu-crosstabs` | Crosstabs... | Tableaux croisés... | |
| 25 | `menu-custom-tables` | Custom Tables... | Tableaux personnalisés... | |
| 26 | `menu-compare-means` | Compare Means | Comparer les moyennes | |
| 27 | `menu-means` | Means... | Moyennes... | |
| 28 | `menu-one-sample-t-test` | One-Sample T Test... | Test t pour un échantillon... | |
| 29 | `menu-independent-samples-t-test` | Independent-Samples T Test... | Test t pour échantillons indépendants... | |
| 30 | `menu-paired-samples-t-test` | Paired-Samples T Test... | Test t pour échantillons appariés... | |
| 31 | `menu-one-way-anova` | One-Way ANOVA... | ANOVA à un facteur... | |
| 32 | `menu-correlate` | Correlate | Corrélation | |
| 33 | `menu-bivariate` | Bivariate... | Bivariée... | |
| 34 | `menu-regression` | Regression | Régression | |
| 35 | `menu-binary-logistic` | Binary Logistic... | Logistique binaire... | |
| 36 | `menu-classify` | Classify | Classification | |
| 37 | `menu-factor` | Factor... | Analyse factorielle... | |
| 38 | `menu-reliability-analysis` | Reliability Analysis... | Analyse de fiabilité... | |
| 39 | `menu-nonparametric-tests` | Nonparametric Tests | Tests non paramétriques | |
| 40 | `menu-graphs` | Graphs | Graphiques | |
| 41 | `menu-chart-builder` | Chart Builder... | Générateur de graphiques... | |
| 42 | `menu-transform` | Transform | Transformation | |
| 43 | `menu-compute-variable` | Compute Variable... | Calculer une variable... | |
| 44 | `menu-recode` | Recode... | Recoder... | |
| 45 | `menu-window` | Window | Fenêtre | |
| 46 | `menu-help` | Help | Aide | |

### Window, status bar and grids

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 47 | `button-ok` | OK | OK | |
| 48 | `button-paste` | Paste | Coller | |
| 49 | `button-reset` | Reset | Réinitialiser | |
| 50 | `button-cancel` | Cancel | Annuler | |
| 51 | `button-close` | Close | Fermer | |
| 52 | `button-save` | Save | Enregistrer | |
| 53 | `button-dont-save` | Don't save | Ne pas enregistrer | |
| 54 | `dialog-syntax` | Syntax | Syntaxe | |
| 55 | `filter-data-file` | Data file | Fichier de données | |
| 56 | `filter-compressed-data-file` | Compressed data file | Fichier de données compressé | |
| 57 | `filter-excel-workbook` | Excel workbook | Classeur Excel | |
| 58 | `filter-web-page` | Web page | Page web | |
| 59 | `filter-pdf-document` | PDF document | Document PDF | |
| 60 | `filter-png-image` | PNG image | Image PNG | |
| 61 | `filter-svg-image` | SVG image | Image SVG | |
| 62 | `window-data` | Data | Données | |
| 63 | `window-untitled` | Untitled | Sans titre | |
| 64 | `window-drop-files` | Drop data, workbook, text, .sps or .scout files to open them | Déposez des fichiers de données, classeurs, textes, .sps ou .scout pour les ouvrir | |
| 65 | `window-one-data-one-syntax` | one data file and one syntax file open at a time | un seul fichier de données et un seul fichier de syntaxe ouverts à la fois | |
| 66 | `window-opens` | Statscraft opens .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps and .scout files | Statscraft ouvre les fichiers .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps et .scout | |
| 67 | `status-ready` | Ready | Prêt | |
| 68 | `status-chart-no-picture` | this kind of chart has no picture yet | ce type de graphique n'a pas encore d'image | |
| 69 | `status-wait-to-delete-output` | wait until the run ends to delete output | attendez la fin de l'exécution pour supprimer les résultats | |
| 70 | `status-wait-for-new-data` | wait until the run ends to start new data | attendez la fin de l'exécution pour créer de nouvelles données | |

### Data View and Variable View

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 71 | `data-wait-for-run` | wait for the running command to finish | attendez la fin de la commande en cours | |
| 72 | `data-no-cases` | no cases | aucune observation | |
| 73 | `data-one-case-at-a-time` | one case at a time | une observation à la fois | |
| 74 | `data-copy` | Copy | Copier | |
| 75 | `data-paste` | Paste | Coller | |
| 76 | `data-delete-case` | Delete case | Supprimer l'observation | |
| 77 | `data-edit` | Edit | Modifier | |
| 78 | `data-sort-ascending` | Sort ascending | Tri croissant | |
| 79 | `data-sort-descending` | Sort descending | Tri décroissant | |
| 80 | `data-sort-ascending-these` | Sort ascending by these | Tri croissant selon celles-ci | |
| 81 | `data-sort-descending-these` | Sort descending by these | Tri décroissant selon celles-ci | |
| 82 | `data-descriptives` | Descriptives | Descriptives | |
| 83 | `data-string-no-mean` | a string variable has no mean | une variable chaîne n'a pas de moyenne | |
| 84 | `data-strings-no-mean` | string variables have no mean | les variables chaîne n'ont pas de moyenne | |
| 85 | `data-frequencies` | Frequencies | Fréquences | |
| 86 | `data-rename` | Rename | Renommer | |
| 87 | `data-insert-variable-before` | Insert variable before | Insérer une variable avant | |
| 88 | `data-delete-variable` | Delete variable | Supprimer la variable | |
| 89 | `data-delete-variables` | Delete variables | Supprimer les variables | |
| 90 | `data-clear-value` | Clear value | Effacer la valeur | |

### Output

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 91 | `output-none-yet` | No output yet | Pas encore de résultats | |
| 92 | `output-copy` | Copy | Copier | |
| 93 | `output-copy-hint` | Copy the selected tables with their layout (Ctrl+C) | Copier les tableaux sélectionnés avec leur mise en forme (Ctrl+C) | |
| 94 | `output-copy-as-text` | Copy as text | Copier comme texte | |
| 95 | `output-copy-as-text-hint` | Tab-separated text, for a spreadsheet | Texte séparé par des tabulations, pour un tableur | |
| 96 | `output-delete` | Delete | Supprimer | |
| 97 | `output-delete-hint` | Delete the selected tables (Delete) | Supprimer les tableaux sélectionnés (Suppr) | |
| 98 | `output-export-hint` | Export the selected tables | Exporter les tableaux sélectionnés | |
| 99 | `output-select-all` | Select all | Tout sélectionner | |
| 100 | `output-clear` | Clear output | Effacer les résultats | |
| 101 | `output-show-element` | Show in the output; Edit > Settings shows or hides whole kinds | Afficher dans les résultats ; Édition > Paramètres affiche ou masque des types entiers | |
| 102 | `output-heading` | Heading | Intertitre | |
| 103 | `output-title` | Title | Titre | |
| 104 | `output-notes` | Notes | Notes | |

### Settings

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 105 | `settings-title` | Settings | Paramètres | |
| 106 | `settings-language` | Language | Langue | |
| 107 | `settings-editor` | Editor | Éditeur | |
| 108 | `settings-grids-and-output` | Grids and output | Grilles et résultats | |
| 109 | `settings-updates` | Updates | Mises à jour | |
| 110 | `settings-ai-agents` | AI agents | Agents IA | |
| 111 | `settings-plugins` | Plugins | Extensions | |
| 112 | `settings-window-language` | Language of the window | Langue de la fenêtre | |
| 113 | `settings-language-system` | System | Système | |
| 114 | `settings-language-note` | The menus and the window change at once. System follows the language of this computer, else English. Syntax keywords, the command line and the contents of output tables stay in English. | Les menus et la fenêtre changent aussitôt. Système suit la langue de cet ordinateur, sinon l'anglais. Les mots-clés de la syntaxe, la ligne de commande et le contenu des tableaux de résultats restent en anglais. | |
| 115 | `settings-syntax-colors` | Syntax colors | Couleurs de la syntaxe | |
| 116 | `settings-wrap` | Wrap long lines | Renvoyer les longues lignes à la ligne | |

### Syntax editor

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 117 | `syntax-run-all` | Run all | Tout exécuter | |
| 118 | `syntax-run-selection` | Run selection | Exécuter la sélection | |
| 119 | `syntax-active` | Active | Actif | |
| 120 | `syntax-find` | Find | Rechercher | |
| 121 | `syntax-match-case` | Match case | Respecter la casse | |
| 122 | `syntax-whole-word` | Whole word | Mot entier | |

### Dialogs: variable picker, Frequencies, Descriptives, Explore, Crosstabs

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 123 | `core-variables` | Variables | Variables | |
| 124 | `core-filter-hint` | Filter | Filtrer | |
| 125 | `core-mr-sets` | Multiple response sets | Ensembles de réponses multiples | |
| 126 | `core-add` | Add | Ajouter | |
| 127 | `core-empty` | empty | vide | |
| 128 | `core-set` | Set | Définir | |
| 129 | `core-dependent-variables` | Dependent variables | Variables dépendantes | |
| 130 | `core-group-by-controls` | Group by (control variables) | Grouper par (variables de contrôle) | |
| 131 | `core-statistics` | Statistics | Statistiques | |
| 132 | `core-percent-of-cases` | Percent of cases | Pourcentage d'observations | |
| 133 | `core-percent-of-sum-within` | Percent of sum, within | Pourcentage de la somme, dans | |
| 134 | `core-a-control-variable` | a control variable | une variable de contrôle | |
| 135 | `core-anova-eta` | Analysis of variance and eta (Layer 1) | Analyse de variance et êta (couche 1) | |
| 136 | `core-linearity` | Test for linearity | Test de linéarité | |
| 137 | `core-show-frequency-tables` | Display frequency tables | Afficher les tableaux de fréquences | |
| 138 | `core-order-rows-by` | Order rows by | Trier les lignes par | |
| 139 | `core-leave-out-tables-over` | Leave out tables with more values than | Omettre les tableaux ayant plus de valeurs que | |
| 140 | `core-percentile-values` | Percentile values | Valeurs de percentiles | |
| 141 | `core-quartiles` | Quartiles | Quartiles | |
| 142 | `core-cut-points` | Cut points for equal groups: | Points de coupure pour des groupes égaux : | |
| 143 | `core-percentiles-field` | Percentiles: | Percentiles : | |
| 144 | `core-display-order` | Display order | Ordre d'affichage | |
| 145 | `core-listwise` | Leave out a case missing on any listed variable | Exclure les observations ayant une valeur manquante sur l'une des variables listées | |
| 146 | `core-save-z-scores` | Save z-scores as new variables | Enregistrer les scores z comme nouvelles variables | |
| 147 | `core-factors-each` | Factors (each on its own) | Facteurs (chacun séparément) | |
| 148 | `core-label-cases-by` | Label cases by | Libeller les observations par | |
| 149 | `core-descriptives-interval` | Descriptives, mean interval at | Descriptives, intervalle de la moyenne à | |
| 150 | `core-m-estimators` | M-estimators (Huber, Tukey, Hampel, Andrews) | M-estimateurs (Huber, Tukey, Hampel, Andrews) | |
| 151 | `core-extreme-values` | Five highest and lowest values | Cinq plus grandes et plus petites valeurs | |
| 152 | `core-explore-percentiles` | Percentiles 5 to 95, with Tukey's hinges | Percentiles 5 à 95, avec les charnières de Tukey | |
| 153 | `core-normality-tests` | Tests of normality (Kolmogorov-Smirnov, Shapiro-Wilk) | Tests de normalité (Kolmogorov-Smirnov, Shapiro-Wilk) | |
| 154 | `core-rows` | Rows | Lignes | |
| 155 | `core-columns` | Columns | Colonnes | |
| 156 | `core-layers` | Layers | Couches | |

### Messages that put a phrase into a sentence

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 157 | `core-whole-number` | { $what } must be a whole number of at least { $least } | { $what } : la valeur doit être un nombre entier d'au moins { $least } | |
| 158 | `core-cannot-name` | { $name } cannot name { $what } | { $name } ne peut pas servir de nom pour { $what } | |
| 159 | `core-percent-range` | { $what } must be above 0 and at most 100 | { $what } : la valeur doit être supérieure à 0 et au plus égale à 100 | |
| 160 | `core-zero-or-more` | { $what } must be 0 or more | { $what } : la valeur doit être égale à 0 ou plus | |
| 161 | `core-add-variable-to` | add at least one variable to { $what } | { $what } : ajoutez au moins une variable | |
