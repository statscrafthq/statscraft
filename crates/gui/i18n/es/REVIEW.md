# Spanish: review sheet for the window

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
| 1 | `menu-file` | File | Archivo | |
| 2 | `menu-open-data` | Open data... | Abrir datos... | |
| 3 | `menu-save-data` | Save data | Guardar datos | |
| 4 | `menu-save-data-as` | Save data as... | Guardar datos como... | |
| 5 | `menu-export-data` | Export data... | Exportar datos... | |
| 6 | `menu-export` | Export... | Exportar... | |
| 7 | `menu-close` | Close | Cerrar | |
| 8 | `menu-exit` | Exit | Salir | |
| 9 | `menu-edit` | Edit | Editar | |
| 10 | `menu-find` | Find... | Buscar... | |
| 11 | `menu-replace` | Replace... | Reemplazar... | |
| 12 | `menu-settings` | Settings... | Configuración... | |
| 13 | `menu-data` | Data | Datos | |
| 14 | `menu-sort-cases` | Sort Cases... | Ordenar casos... | |
| 15 | `menu-select-cases` | Select Cases... | Seleccionar casos... | |
| 16 | `menu-weight-cases` | Weight Cases... | Ponderar casos... | |
| 17 | `menu-aggregate` | Aggregate... | Agregar... | |
| 18 | `menu-merge-files` | Merge Files | Fusionar archivos | |
| 19 | `menu-analyze` | Analyze | Analizar | |
| 20 | `menu-descriptive-statistics` | Descriptive Statistics | Estadísticos descriptivos | |
| 21 | `menu-frequencies` | Frequencies... | Frecuencias... | |
| 22 | `menu-descriptives` | Descriptives... | Descriptivos... | |
| 23 | `menu-explore` | Explore... | Explorar... | |
| 24 | `menu-crosstabs` | Crosstabs... | Tablas cruzadas... | |
| 25 | `menu-custom-tables` | Custom Tables... | Tablas personalizadas... | |
| 26 | `menu-compare-means` | Compare Means | Comparar medias | |
| 27 | `menu-means` | Means... | Medias... | |
| 28 | `menu-one-sample-t-test` | One-Sample T Test... | Prueba T para una muestra... | |
| 29 | `menu-independent-samples-t-test` | Independent-Samples T Test... | Prueba T para muestras independientes... | |
| 30 | `menu-paired-samples-t-test` | Paired-Samples T Test... | Prueba T para muestras relacionadas... | |
| 31 | `menu-one-way-anova` | One-Way ANOVA... | ANOVA de un factor... | |
| 32 | `menu-correlate` | Correlate | Correlacionar | |
| 33 | `menu-bivariate` | Bivariate... | Bivariadas... | |
| 34 | `menu-regression` | Regression | Regresión | |
| 35 | `menu-binary-logistic` | Binary Logistic... | Logística binaria... | |
| 36 | `menu-classify` | Classify | Clasificar | |
| 37 | `menu-factor` | Factor... | Factor... | |
| 38 | `menu-reliability-analysis` | Reliability Analysis... | Análisis de fiabilidad... | |
| 39 | `menu-nonparametric-tests` | Nonparametric Tests | Pruebas no paramétricas | |
| 40 | `menu-graphs` | Graphs | Gráficos | |
| 41 | `menu-chart-builder` | Chart Builder... | Generador de gráficos... | |
| 42 | `menu-transform` | Transform | Transformar | |
| 43 | `menu-compute-variable` | Compute Variable... | Calcular variable... | |
| 44 | `menu-recode` | Recode... | Recodificar... | |
| 45 | `menu-window` | Window | Ventana | |
| 46 | `menu-help` | Help | Ayuda | |

### Window, status bar and grids

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 47 | `button-ok` | OK | Aceptar | |
| 48 | `button-paste` | Paste | Pegar | |
| 49 | `button-reset` | Reset | Restablecer | |
| 50 | `button-cancel` | Cancel | Cancelar | |
| 51 | `button-close` | Close | Cerrar | |
| 52 | `button-save` | Save | Guardar | |
| 53 | `button-dont-save` | Don't save | No guardar | |
| 54 | `dialog-syntax` | Syntax | Sintaxis | |
| 55 | `filter-data-file` | Data file | Archivo de datos | |
| 56 | `filter-compressed-data-file` | Compressed data file | Archivo de datos comprimido | |
| 57 | `filter-excel-workbook` | Excel workbook | Libro de Excel | |
| 58 | `filter-web-page` | Web page | Página web | |
| 59 | `filter-pdf-document` | PDF document | Documento PDF | |
| 60 | `filter-png-image` | PNG image | Imagen PNG | |
| 61 | `filter-svg-image` | SVG image | Imagen SVG | |
| 62 | `window-data` | Data | Datos | |
| 63 | `window-untitled` | Untitled | Sin título | |
| 64 | `window-drop-files` | Drop data, workbook, text, .sps or .scout files to open them | Suelte archivos de datos, libros, texto, .sps o .scout para abrirlos | |
| 65 | `window-one-data-one-syntax` | one data file and one syntax file open at a time | se abre un archivo de datos y uno de sintaxis cada vez | |
| 66 | `window-opens` | Statscraft opens .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps and .scout files | Statscraft abre archivos .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps y .scout | |
| 67 | `status-ready` | Ready | Listo | |
| 68 | `status-chart-no-picture` | this kind of chart has no picture yet | este tipo de gráfico todavía no tiene imagen | |
| 69 | `status-wait-to-delete-output` | wait until the run ends to delete output | espere a que termine la ejecución para eliminar resultados | |
| 70 | `status-wait-for-new-data` | wait until the run ends to start new data | espere a que termine la ejecución para empezar datos nuevos | |

### Data View and Variable View

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 71 | `data-wait-for-run` | wait for the running command to finish | espere a que termine el comando en curso | |
| 72 | `data-no-cases` | no cases | no hay casos | |
| 73 | `data-one-case-at-a-time` | one case at a time | solo un caso cada vez | |
| 74 | `data-copy` | Copy | Copiar | |
| 75 | `data-paste` | Paste | Pegar | |
| 76 | `data-delete-case` | Delete case | Eliminar caso | |
| 77 | `data-edit` | Edit | Editar | |
| 78 | `data-sort-ascending` | Sort ascending | Orden ascendente | |
| 79 | `data-sort-descending` | Sort descending | Orden descendente | |
| 80 | `data-sort-ascending-these` | Sort ascending by these | Orden ascendente por estas | |
| 81 | `data-sort-descending-these` | Sort descending by these | Orden descendente por estas | |
| 82 | `data-descriptives` | Descriptives | Descriptivos | |
| 83 | `data-string-no-mean` | a string variable has no mean | una variable de cadena no tiene media | |
| 84 | `data-strings-no-mean` | string variables have no mean | las variables de cadena no tienen media | |
| 85 | `data-frequencies` | Frequencies | Frecuencias | |
| 86 | `data-rename` | Rename | Cambiar nombre | |
| 87 | `data-insert-variable-before` | Insert variable before | Insertar variable antes | |
| 88 | `data-delete-variable` | Delete variable | Eliminar variable | |
| 89 | `data-delete-variables` | Delete variables | Eliminar variables | |
| 90 | `data-clear-value` | Clear value | Borrar valor | |

### Output

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 91 | `output-none-yet` | No output yet | Todavía no hay resultados | |
| 92 | `output-copy` | Copy | Copiar | |
| 93 | `output-copy-hint` | Copy the selected tables with their layout (Ctrl+C) | Copiar las tablas seleccionadas con su formato (Ctrl+C) | |
| 94 | `output-copy-as-text` | Copy as text | Copiar como texto | |
| 95 | `output-copy-as-text-hint` | Tab-separated text, for a spreadsheet | Texto separado por tabuladores, para una hoja de cálculo | |
| 96 | `output-delete` | Delete | Eliminar | |
| 97 | `output-delete-hint` | Delete the selected tables (Delete) | Eliminar las tablas seleccionadas (Supr) | |
| 98 | `output-export-hint` | Export the selected tables | Exportar las tablas seleccionadas | |
| 99 | `output-select-all` | Select all | Seleccionar todo | |
| 100 | `output-clear` | Clear output | Vaciar resultados | |
| 101 | `output-show-element` | Show in the output; Edit > Settings shows or hides whole kinds | Mostrar en los resultados; Editar > Configuración muestra u oculta tipos completos | |
| 102 | `output-heading` | Heading | Encabezado | |
| 103 | `output-title` | Title | Título | |
| 104 | `output-notes` | Notes | Notas | |

### Settings

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 105 | `settings-title` | Settings | Configuración | |
| 106 | `settings-language` | Language | Idioma | |
| 107 | `settings-editor` | Editor | Editor | |
| 108 | `settings-grids-and-output` | Grids and output | Cuadrículas y resultados | |
| 109 | `settings-updates` | Updates | Actualizaciones | |
| 110 | `settings-ai-agents` | AI agents | Agentes de IA | |
| 111 | `settings-plugins` | Plugins | Complementos | |
| 112 | `settings-window-language` | Language of the window | Idioma de la ventana | |
| 113 | `settings-language-system` | System | Sistema | |
| 114 | `settings-language-note` | The menus and the window change at once. System follows the language of this computer, else English. Syntax keywords, the command line and the contents of output tables stay in English. | Los menús y la ventana cambian al instante. Sistema sigue el idioma de este equipo; si no está disponible, se usa el inglés. Las palabras clave de la sintaxis, la línea de comandos y el contenido de las tablas de resultados siguen en inglés. | |
| 115 | `settings-syntax-colors` | Syntax colors | Colores de la sintaxis | |
| 116 | `settings-wrap` | Wrap long lines | Ajustar las líneas largas | |

### Syntax editor

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 117 | `syntax-run-all` | Run all | Ejecutar todo | |
| 118 | `syntax-run-selection` | Run selection | Ejecutar selección | |
| 119 | `syntax-active` | Active | Activo | |
| 120 | `syntax-find` | Find | Buscar | |
| 121 | `syntax-match-case` | Match case | Coincidir mayúsculas y minúsculas | |
| 122 | `syntax-whole-word` | Whole word | Palabra completa | |

### Dialogs: variable picker, Frequencies, Descriptives, Explore, Crosstabs

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 123 | `core-variables` | Variables | Variables | |
| 124 | `core-filter-hint` | Filter | Filtrar | |
| 125 | `core-mr-sets` | Multiple response sets | Conjuntos de respuestas múltiples | |
| 126 | `core-add` | Add | Añadir | |
| 127 | `core-empty` | empty | vacío | |
| 128 | `core-set` | Set | Asignar | |
| 129 | `core-dependent-variables` | Dependent variables | Variables dependientes | |
| 130 | `core-group-by-controls` | Group by (control variables) | Agrupar por (variables de control) | |
| 131 | `core-statistics` | Statistics | Estadísticos | |
| 132 | `core-percent-of-cases` | Percent of cases | Porcentaje de casos | |
| 133 | `core-percent-of-sum-within` | Percent of sum, within | Porcentaje de la suma, dentro de | |
| 134 | `core-a-control-variable` | a control variable | una variable de control | |
| 135 | `core-anova-eta` | Analysis of variance and eta (Layer 1) | Análisis de varianza y eta (capa 1) | |
| 136 | `core-linearity` | Test for linearity | Prueba de linealidad | |
| 137 | `core-show-frequency-tables` | Display frequency tables | Mostrar tablas de frecuencias | |
| 138 | `core-order-rows-by` | Order rows by | Ordenar filas por | |
| 139 | `core-leave-out-tables-over` | Leave out tables with more values than | Omitir tablas con más valores que | |
| 140 | `core-percentile-values` | Percentile values | Valores percentiles | |
| 141 | `core-quartiles` | Quartiles | Cuartiles | |
| 142 | `core-cut-points` | Cut points for equal groups: | Puntos de corte para grupos iguales: | |
| 143 | `core-percentiles-field` | Percentiles: | Percentiles: | |
| 144 | `core-display-order` | Display order | Orden de presentación | |
| 145 | `core-listwise` | Leave out a case missing on any listed variable | Excluir los casos con un valor perdido en alguna variable de la lista | |
| 146 | `core-save-z-scores` | Save z-scores as new variables | Guardar puntuaciones z como variables nuevas | |
| 147 | `core-factors-each` | Factors (each on its own) | Factores (cada uno por separado) | |
| 148 | `core-label-cases-by` | Label cases by | Etiquetar casos por | |
| 149 | `core-descriptives-interval` | Descriptives, mean interval at | Descriptivos, intervalo de la media al | |
| 150 | `core-m-estimators` | M-estimators (Huber, Tukey, Hampel, Andrews) | Estimadores M (Huber, Tukey, Hampel, Andrews) | |
| 151 | `core-extreme-values` | Five highest and lowest values | Cinco valores mayores y menores | |
| 152 | `core-explore-percentiles` | Percentiles 5 to 95, with Tukey's hinges | Percentiles 5 a 95, con bisagras de Tukey | |
| 153 | `core-normality-tests` | Tests of normality (Kolmogorov-Smirnov, Shapiro-Wilk) | Pruebas de normalidad (Kolmogorov-Smirnov, Shapiro-Wilk) | |
| 154 | `core-rows` | Rows | Filas | |
| 155 | `core-columns` | Columns | Columnas | |
| 156 | `core-layers` | Layers | Capas | |

### Messages that put a phrase into a sentence

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 157 | `core-whole-number` | { $what } must be a whole number of at least { $least } | { $what }: debe ser un número entero de al menos { $least } | |
| 158 | `core-cannot-name` | { $name } cannot name { $what } | { $name } no sirve como nombre de { $what } | |
| 159 | `core-percent-range` | { $what } must be above 0 and at most 100 | { $what }: debe ser mayor que 0 y como máximo 100 | |
| 160 | `core-zero-or-more` | { $what } must be 0 or more | { $what }: debe ser 0 o más | |
| 161 | `core-add-variable-to` | add at least one variable to { $what } | añada al menos una variable a { $what } | |
