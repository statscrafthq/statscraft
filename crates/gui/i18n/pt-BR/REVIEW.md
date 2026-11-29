# Portuguese (Brazil): review sheet for the window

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
| 1 | `menu-file` | File | Arquivo | |
| 2 | `menu-open-data` | Open data... | Abrir dados... | |
| 3 | `menu-save-data` | Save data | Salvar dados | |
| 4 | `menu-save-data-as` | Save data as... | Salvar dados como... | |
| 5 | `menu-export-data` | Export data... | Exportar dados... | |
| 6 | `menu-export` | Export... | Exportar... | |
| 7 | `menu-close` | Close | Fechar | |
| 8 | `menu-exit` | Exit | Sair | |
| 9 | `menu-edit` | Edit | Editar | |
| 10 | `menu-find` | Find... | Localizar... | |
| 11 | `menu-replace` | Replace... | Substituir... | |
| 12 | `menu-settings` | Settings... | Configurações... | |
| 13 | `menu-data` | Data | Dados | |
| 14 | `menu-sort-cases` | Sort Cases... | Ordenar casos... | |
| 15 | `menu-select-cases` | Select Cases... | Selecionar casos... | |
| 16 | `menu-weight-cases` | Weight Cases... | Ponderar casos... | |
| 17 | `menu-aggregate` | Aggregate... | Agregar... | |
| 18 | `menu-merge-files` | Merge Files | Mesclar arquivos | |
| 19 | `menu-analyze` | Analyze | Analisar | |
| 20 | `menu-descriptive-statistics` | Descriptive Statistics | Estatísticas descritivas | |
| 21 | `menu-frequencies` | Frequencies... | Frequências... | |
| 22 | `menu-descriptives` | Descriptives... | Descritivas... | |
| 23 | `menu-explore` | Explore... | Explorar... | |
| 24 | `menu-crosstabs` | Crosstabs... | Tabelas cruzadas... | |
| 25 | `menu-custom-tables` | Custom Tables... | Tabelas personalizadas... | |
| 26 | `menu-compare-means` | Compare Means | Comparar médias | |
| 27 | `menu-means` | Means... | Médias... | |
| 28 | `menu-one-sample-t-test` | One-Sample T Test... | Teste t de uma amostra... | |
| 29 | `menu-independent-samples-t-test` | Independent-Samples T Test... | Teste t de amostras independentes... | |
| 30 | `menu-paired-samples-t-test` | Paired-Samples T Test... | Teste t de amostras pareadas... | |
| 31 | `menu-one-way-anova` | One-Way ANOVA... | ANOVA de um fator... | |
| 32 | `menu-correlate` | Correlate | Correlacionar | |
| 33 | `menu-bivariate` | Bivariate... | Bivariada... | |
| 34 | `menu-regression` | Regression | Regressão | |
| 35 | `menu-binary-logistic` | Binary Logistic... | Logística binária... | |
| 36 | `menu-classify` | Classify | Classificar | |
| 37 | `menu-factor` | Factor... | Fatorial... | |
| 38 | `menu-reliability-analysis` | Reliability Analysis... | Análise de confiabilidade... | |
| 39 | `menu-nonparametric-tests` | Nonparametric Tests | Testes não paramétricos | |
| 40 | `menu-graphs` | Graphs | Gráficos | |
| 41 | `menu-chart-builder` | Chart Builder... | Construtor de gráficos... | |
| 42 | `menu-transform` | Transform | Transformar | |
| 43 | `menu-compute-variable` | Compute Variable... | Calcular variável... | |
| 44 | `menu-recode` | Recode... | Recodificar... | |
| 45 | `menu-window` | Window | Janela | |
| 46 | `menu-help` | Help | Ajuda | |

### Window, status bar and grids

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 47 | `button-ok` | OK | OK | |
| 48 | `button-paste` | Paste | Colar | |
| 49 | `button-reset` | Reset | Redefinir | |
| 50 | `button-cancel` | Cancel | Cancelar | |
| 51 | `button-close` | Close | Fechar | |
| 52 | `button-save` | Save | Salvar | |
| 53 | `button-dont-save` | Don't save | Não salvar | |
| 54 | `dialog-syntax` | Syntax | Sintaxe | |
| 55 | `filter-data-file` | Data file | Arquivo de dados | |
| 56 | `filter-compressed-data-file` | Compressed data file | Arquivo de dados compactado | |
| 57 | `filter-excel-workbook` | Excel workbook | Pasta de trabalho do Excel | |
| 58 | `filter-web-page` | Web page | Página da web | |
| 59 | `filter-pdf-document` | PDF document | Documento PDF | |
| 60 | `filter-png-image` | PNG image | Imagem PNG | |
| 61 | `filter-svg-image` | SVG image | Imagem SVG | |
| 62 | `window-data` | Data | Dados | |
| 63 | `window-untitled` | Untitled | Sem título | |
| 64 | `window-drop-files` | Drop data, workbook, text, .sps or .scout files to open them | Solte arquivos de dados, pastas de trabalho, texto, .sps ou .scout para abri-los | |
| 65 | `window-one-data-one-syntax` | one data file and one syntax file open at a time | um arquivo de dados e um arquivo de sintaxe abertos por vez | |
| 66 | `window-opens` | Statscraft opens .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps and .scout files | O Statscraft abre arquivos .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps e .scout | |
| 67 | `status-ready` | Ready | Pronto | |
| 68 | `status-chart-no-picture` | this kind of chart has no picture yet | este tipo de gráfico ainda não tem imagem | |
| 69 | `status-wait-to-delete-output` | wait until the run ends to delete output | espere a execução terminar para excluir resultados | |
| 70 | `status-wait-for-new-data` | wait until the run ends to start new data | espere a execução terminar para iniciar novos dados | |

### Data View and Variable View

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 71 | `data-wait-for-run` | wait for the running command to finish | espere o comando em execução terminar | |
| 72 | `data-no-cases` | no cases | nenhum caso | |
| 73 | `data-one-case-at-a-time` | one case at a time | um caso por vez | |
| 74 | `data-copy` | Copy | Copiar | |
| 75 | `data-paste` | Paste | Colar | |
| 76 | `data-delete-case` | Delete case | Excluir caso | |
| 77 | `data-edit` | Edit | Editar | |
| 78 | `data-sort-ascending` | Sort ascending | Ordem crescente | |
| 79 | `data-sort-descending` | Sort descending | Ordem decrescente | |
| 80 | `data-sort-ascending-these` | Sort ascending by these | Ordem crescente por estas | |
| 81 | `data-sort-descending-these` | Sort descending by these | Ordem decrescente por estas | |
| 82 | `data-descriptives` | Descriptives | Descritivas | |
| 83 | `data-string-no-mean` | a string variable has no mean | uma variável de texto não tem média | |
| 84 | `data-strings-no-mean` | string variables have no mean | variáveis de texto não têm média | |
| 85 | `data-frequencies` | Frequencies | Frequências | |
| 86 | `data-rename` | Rename | Renomear | |
| 87 | `data-insert-variable-before` | Insert variable before | Inserir variável antes | |
| 88 | `data-delete-variable` | Delete variable | Excluir variável | |
| 89 | `data-delete-variables` | Delete variables | Excluir variáveis | |
| 90 | `data-clear-value` | Clear value | Limpar valor | |

### Output

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 91 | `output-none-yet` | No output yet | Ainda sem resultados | |
| 92 | `output-copy` | Copy | Copiar | |
| 93 | `output-copy-hint` | Copy the selected tables with their layout (Ctrl+C) | Copia as tabelas selecionadas com o layout (Ctrl+C) | |
| 94 | `output-copy-as-text` | Copy as text | Copiar como texto | |
| 95 | `output-copy-as-text-hint` | Tab-separated text, for a spreadsheet | Texto separado por tabulações, para uma planilha | |
| 96 | `output-delete` | Delete | Excluir | |
| 97 | `output-delete-hint` | Delete the selected tables (Delete) | Exclui as tabelas selecionadas (Delete) | |
| 98 | `output-export-hint` | Export the selected tables | Exporta as tabelas selecionadas | |
| 99 | `output-select-all` | Select all | Selecionar tudo | |
| 100 | `output-clear` | Clear output | Limpar resultados | |
| 101 | `output-show-element` | Show in the output; Edit > Settings shows or hides whole kinds | Mostrar nos resultados; Editar > Configurações mostra ou oculta tipos inteiros | |
| 102 | `output-heading` | Heading | Cabeçalho | |
| 103 | `output-title` | Title | Título | |
| 104 | `output-notes` | Notes | Notas | |

### Settings

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 105 | `settings-title` | Settings | Configurações | |
| 106 | `settings-language` | Language | Idioma | |
| 107 | `settings-editor` | Editor | Editor | |
| 108 | `settings-grids-and-output` | Grids and output | Grades e resultados | |
| 109 | `settings-updates` | Updates | Atualizações | |
| 110 | `settings-ai-agents` | AI agents | Agentes de IA | |
| 111 | `settings-plugins` | Plugins | Plugins | |
| 112 | `settings-window-language` | Language of the window | Idioma da janela | |
| 113 | `settings-language-system` | System | Sistema | |
| 114 | `settings-language-note` | The menus and the window change at once. System follows the language of this computer, else English. Syntax keywords, the command line and the contents of output tables stay in English. | Os menus e a janela mudam na hora. Sistema segue o idioma deste computador, ou inglês se não houver tradução. As palavras-chave da sintaxe, a linha de comando e o conteúdo das tabelas de resultados continuam em inglês. | |
| 115 | `settings-syntax-colors` | Syntax colors | Cores da sintaxe | |
| 116 | `settings-wrap` | Wrap long lines | Quebrar linhas longas | |

### Syntax editor

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 117 | `syntax-run-all` | Run all | Executar tudo | |
| 118 | `syntax-run-selection` | Run selection | Executar seleção | |
| 119 | `syntax-active` | Active | Ativo | |
| 120 | `syntax-find` | Find | Localizar | |
| 121 | `syntax-match-case` | Match case | Diferenciar maiúsculas | |
| 122 | `syntax-whole-word` | Whole word | Palavra inteira | |

### Dialogs: variable picker, Frequencies, Descriptives, Explore, Crosstabs

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 123 | `core-variables` | Variables | Variáveis | |
| 124 | `core-filter-hint` | Filter | Filtrar | |
| 125 | `core-mr-sets` | Multiple response sets | Conjuntos de respostas múltiplas | |
| 126 | `core-add` | Add | Adicionar | |
| 127 | `core-empty` | empty | vazio | |
| 128 | `core-set` | Set | Definir | |
| 129 | `core-dependent-variables` | Dependent variables | Variáveis dependentes | |
| 130 | `core-group-by-controls` | Group by (control variables) | Agrupar por (variáveis de controle) | |
| 131 | `core-statistics` | Statistics | Estatísticas | |
| 132 | `core-percent-of-cases` | Percent of cases | Porcentagem de casos | |
| 133 | `core-percent-of-sum-within` | Percent of sum, within | Porcentagem da soma, dentro de | |
| 134 | `core-a-control-variable` | a control variable | uma variável de controle | |
| 135 | `core-anova-eta` | Analysis of variance and eta (Layer 1) | Análise de variância e eta (camada 1) | |
| 136 | `core-linearity` | Test for linearity | Teste de linearidade | |
| 137 | `core-show-frequency-tables` | Display frequency tables | Exibir tabelas de frequências | |
| 138 | `core-order-rows-by` | Order rows by | Ordenar linhas por | |
| 139 | `core-leave-out-tables-over` | Leave out tables with more values than | Omitir tabelas com mais valores que | |
| 140 | `core-percentile-values` | Percentile values | Valores de percentis | |
| 141 | `core-quartiles` | Quartiles | Quartis | |
| 142 | `core-cut-points` | Cut points for equal groups: | Pontos de corte para grupos iguais: | |
| 143 | `core-percentiles-field` | Percentiles: | Percentis: | |
| 144 | `core-display-order` | Display order | Ordem de exibição | |
| 145 | `core-listwise` | Leave out a case missing on any listed variable | Excluir o caso com valor ausente em qualquer variável da lista | |
| 146 | `core-save-z-scores` | Save z-scores as new variables | Salvar escores z como novas variáveis | |
| 147 | `core-factors-each` | Factors (each on its own) | Fatores (cada um separadamente) | |
| 148 | `core-label-cases-by` | Label cases by | Rotular casos por | |
| 149 | `core-descriptives-interval` | Descriptives, mean interval at | Descritivas, intervalo da média em | |
| 150 | `core-m-estimators` | M-estimators (Huber, Tukey, Hampel, Andrews) | Estimadores M (Huber, Tukey, Hampel, Andrews) | |
| 151 | `core-extreme-values` | Five highest and lowest values | Cinco maiores e menores valores | |
| 152 | `core-explore-percentiles` | Percentiles 5 to 95, with Tukey's hinges | Percentis 5 a 95, com dobradiças de Tukey | |
| 153 | `core-normality-tests` | Tests of normality (Kolmogorov-Smirnov, Shapiro-Wilk) | Testes de normalidade (Kolmogorov-Smirnov, Shapiro-Wilk) | |
| 154 | `core-rows` | Rows | Linhas | |
| 155 | `core-columns` | Columns | Colunas | |
| 156 | `core-layers` | Layers | Camadas | |

### Messages that put a phrase into a sentence

| # | Key | English | Now in the window | Your wording |
|---|---|---|---|---|
| 157 | `core-whole-number` | { $what } must be a whole number of at least { $least } | { $what }: use um número inteiro de pelo menos { $least } | |
| 158 | `core-cannot-name` | { $name } cannot name { $what } | { $name } não serve como nome para { $what } | |
| 159 | `core-percent-range` | { $what } must be above 0 and at most 100 | { $what }: use um valor maior que 0 e no máximo 100 | |
| 160 | `core-zero-or-more` | { $what } must be 0 or more | { $what }: use 0 ou mais | |
| 161 | `core-add-variable-to` | add at least one variable to { $what } | { $what }: adicione pelo menos uma variável | |
