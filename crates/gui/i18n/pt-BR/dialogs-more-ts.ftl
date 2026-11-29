# More dialogs, part ts (filled by key; see dialogs-more.ftl for the shared ones).

## Window titles

more-ts-title-auto = Autocorrelações
more-ts-title-cross = Correlações cruzadas
more-ts-title-season = Decomposição sazonal
more-ts-title-create = Criar série temporal
more-ts-title-options = Opções de séries temporais
more-ts-title-dates = Definir datas
more-ts-title-smoothing = Suavização exponencial
more-ts-title-forecast = Período de previsão
more-ts-title-range = Selecionar casos por intervalo de tempo
more-ts-title-case-plots = Gráficos de casos
more-ts-title-sequence = Gráficos de sequência
more-ts-title-spectra = Análise espectral
more-ts-title-areg = Autorregressão
more-ts-title-2sls = Mínimos quadrados em dois estágios
more-ts-title-tsmodel = Criar modelos
more-ts-title-tsapply = Aplicar modelos

## Autocorrelations and cross-correlations

more-ts-autocorrelations = Autocorrelações
more-ts-partial = Autocorrelações parciais
more-ts-both = Ambas
more-ts-series = Séries
more-ts-paired = Cada série é pareada com cada uma das seguintes
more-ts-show = Mostrar
more-ts-most-lags = Máximo de defasagens
more-ts-empty-tset-7 = Vazio: a configuração de TSET, inicialmente 7
more-ts-empty-tset-16 = Vazio: a configuração de TSET, inicialmente 16
more-ts-se-autocorrelations = Erros padrão das autocorrelações
more-ts-independence = Independência (ruído branco)
more-ts-bartlett-ma = Bartlett (média móvel)
more-ts-transform = Transformar
more-ts-natural-log-before = Log natural (antes da diferenciação)
more-ts-difference-degree = Diferença, grau
more-ts-seasonal-difference-degree = Diferença sazonal, grau
more-ts-period-lower = período
more-ts-empty-period-tset = Um período vazio usa TSET PERIOD ou as variáveis de data
more-ts-what-max-lag = a defasagem máxima
more-ts-what-diff = o grau de diferenciação
more-ts-what-sdiff = o grau de diferenciação sazonal
more-ts-what-period = o período
more-ts-two-series = adicione pelo menos duas séries

## Seasonal decomposition

more-ts-additive = Aditivo
more-ts-multiplicative = Multiplicativo
more-ts-ma-even = Média móvel para um período par
more-ts-ma-plus-one = Sobre o período mais 1, meio peso nas duas pontas
more-ts-ma-equal = Sobre o período, pesos iguais
more-ts-period = Período
more-ts-empty-tset-period = Vazio: TSET PERIOD ou as variáveis de data

## Create time series

more-ts-new-series = Nova série
more-ts-none-yet = nenhuma ainda: escolha séries, selecione uma função e adicione
more-ts-names-blanks = Os nomes são separados por espaços: FFT gera dois, um intervalo de defasagens gera um por ordem
more-ts-add-picked = Adicionar séries escolhidas
more-ts-pick-pairs = Escolha as partes real e imaginária em pares
more-ts-fn-csum = Total acumulado
more-ts-fn-diff = Diferença
more-ts-fn-sdiff = Diferença sazonal
more-ts-fn-lag = Defasagem
more-ts-fn-lead = Avanço
more-ts-fn-ma = Média móvel centrada
more-ts-fn-rmed = Mediana móvel
more-ts-fn-pma = Média móvel anterior
more-ts-fn-t4253h = Suavização (T4253H)
more-ts-fn-fft = Transformada rápida de Fourier
more-ts-fn-ifft = Transformada inversa de Fourier
more-ts-order = Ordem
more-ts-last-order = Última ordem
more-ts-span = Amplitude
more-ts-min-span = Amplitude mínima
more-ts-what-fn-part = { $part } de { $function }
more-ts-type-what = digite { $what }
more-ts-at-least-order = { $what }: use um valor igual ou maior que a ordem
more-ts-at-most-span = { $what }: use um valor igual ou menor que a amplitude
more-ts-give-names =
    { $function } de { $series } gera { $count } séries: informe { $count } { $count ->
        [one] nome novo
       *[other] nomes novos
    }
more-ts-cannot-name = { $name } não pode nomear uma variável
more-ts-already-variable = { $name } já é uma variável
more-ts-given-twice = { $name } foi informado duas vezes
more-ts-one-new-series = adicione pelo menos uma série nova

## Time series options

more-ts-newvar-current = Salvá-las, substituindo as do último procedimento
more-ts-newvar-none = Não salvá-las
more-ts-newvar-all = Salvá-las, mantendo as anteriores
more-ts-print-default = Padrão
more-ts-print-brief = Resumida
more-ts-print-detailed = Detalhada
more-ts-what-most-new = o máximo de variáveis novas
more-ts-what-most-auto = o máximo de defasagens de autocorrelação
more-ts-what-most-cross = o máximo de defasagens de correlação cruzada
more-ts-change-setting = altere uma configuração ou parta dos padrões
more-ts-only-changed = Somente as configurações que você alterar são gravadas; as demais mantêm os valores da sessão
more-ts-reset-first = Antes, restaurar todas as configurações ao valor inicial
more-ts-new-variables = Novas variáveis
more-ts-most-new-vars = Máximo de variáveis novas por procedimento
more-ts-most-auto-lags = Máximo de defasagens de autocorrelação
more-ts-most-cross-lags = Máximo de defasagens de correlação cruzada
more-ts-confidence = Nível de confiança (%)
more-ts-bartlett-se = Erros padrão de Bartlett para autocorrelações

## Define dates

more-ts-year = Ano
more-ts-quarter = Trimestre
more-ts-month = Mês
more-ts-week = Semana
more-ts-day = Dia
more-ts-hour = Hora
more-ts-minute = Minuto
more-ts-second = Segundo
more-ts-cycle = Ciclo
more-ts-observation = Observação
more-ts-unit-obs = obs
more-ts-cases-are = Os casos são
more-ts-cases-years = Anos
more-ts-cases-years-quarters = Anos, trimestres
more-ts-cases-years-months = Anos, meses
more-ts-cases-years-quarters-months = Anos, trimestres, meses
more-ts-cases-days = Dias
more-ts-cases-weeks-days = Semanas, dias
more-ts-cases-weeks-workdays-5 = Semanas, dias úteis (5)
more-ts-cases-weeks-workdays-6 = Semanas, dias úteis (6)
more-ts-cases-hours = Horas
more-ts-cases-days-hours = Dias, horas
more-ts-cases-days-workhours = Dias, horas de trabalho (8)
more-ts-cases-weeks-days-hours = Semanas, dias, horas
more-ts-cases-weeks-workdays-hours = Semanas, dias úteis (5), horas (8)
more-ts-cases-minutes = Minutos
more-ts-cases-hours-minutes = Horas, minutos
more-ts-cases-days-hours-minutes = Dias, horas, minutos
more-ts-cases-seconds = Segundos
more-ts-cases-minutes-seconds = Minutos, segundos
more-ts-cases-hours-minutes-seconds = Horas, minutos, segundos
more-ts-cases-cycles = Ciclos de um período à sua escolha
more-ts-first-case = Primeiro caso
more-ts-obs-per-cycle = Observações por ciclo
more-ts-dates-note = Vazio: o primeiro valor do seu tipo. As variáveis de data anteriores são substituídas.
more-ts-what-cycle-period = o período do ciclo
more-ts-type-cycle-period = digite o período do ciclo
more-ts-what-first = o primeiro valor de { $part }
more-ts-from-to = { $what }: use um valor de { $low } a { $high }

## Exponential smoothing

more-ts-needs-period = um modelo sazonal exige um período: digite-o ou defina as datas antes
more-ts-model-nn = Simples: sem tendência, sem sazonalidade
more-ts-model-na = Sem tendência, sazonalidade aditiva
more-ts-model-nm = Sem tendência, sazonalidade multiplicativa
more-ts-model-ln = Holt: tendência linear, sem sazonalidade
more-ts-model-la = Tendência linear, sazonalidade aditiva
more-ts-model-lm = Winters: tendência linear, sazonalidade multiplicativa
more-ts-model-en = Tendência exponencial, sem sazonalidade
more-ts-model-ea = Tendência exponencial, sazonalidade aditiva
more-ts-model-em = Tendência exponencial, sazonalidade multiplicativa
more-ts-model-dn = Tendência amortecida, sem sazonalidade
more-ts-model-da = Tendência amortecida, sazonalidade aditiva
more-ts-model-dm = Tendência amortecida, sazonalidade multiplicativa
more-ts-level = Nível
more-ts-trend = Tendência
more-ts-season = Sazonalidade
more-ts-trend-damping = Amortecimento da tendência
more-ts-param-open = { $name } deve ser maior que 0 e menor que 1
more-ts-param-closed = { $name } deve estar entre 0 e 1
more-ts-what-grid = a grade de { $name }
more-ts-grid-all-or-none = { $what }: informe o início, o fim e o passo, ou nenhum deles
more-ts-what-grid-start = o início para { $what }
more-ts-what-grid-end = o fim para { $what }
more-ts-what-grid-step = o passo para { $what }
more-ts-grid-open = { $what }: o início e o fim devem ficar acima de 0 e abaixo de 1
more-ts-grid-closed = { $what }: o início e o fim devem ficar de 0 a 1
more-ts-grid-order = { $what }: o fim deve ser igual ou maior que o início
more-ts-grid-step = { $what }: o passo deve ser maior que 0 e no máximo o fim menos o início
more-ts-alpha-em = ALPHA deve ser maior que 0 no modelo exponencial multiplicativo
more-ts-what-start-level = o nível inicial
more-ts-what-start-trend = a tendência inicial
more-ts-factor-count = informe { $period } fatores sazonais, um para cada caso do período
more-ts-factors-positive = os fatores sazonais multiplicativos devem ser maiores que 0
more-ts-factors-form = os fatores sazonais são números ou o nome de uma variável
more-ts-not-variable = { $name } não é uma variável
more-ts-initial-factors = Fatores sazonais iniciais
more-ts-factors-note = Vazio: calculados a partir da série. Ou um número por caso do período, ou uma variável que os contenha, como a salva por SEASON
more-ts-smoothing-parameters = Parâmetros de suavização
more-ts-parameters-note = O modelo usa somente os parâmetros mostrados. Uma grade com campos vazios usa o próprio intervalo.
more-ts-start-level = Nível inicial
more-ts-and-trend = e tendência
more-ts-off-computed = Desativado: calculados a partir dos primeiros casos
more-ts-apply-smoothing = Aplicar a suavização exponencial anterior
more-ts-value = Valor
more-ts-grid-from = Grade de
more-ts-to = a
more-ts-by = passo

## ARIMA and autoregression

more-ts-constant-tset = Conforme TSET (inicialmente incluída)
more-ts-constant-in = Incluída
more-ts-constant-out = Omitida
more-ts-log-none = Nenhuma
more-ts-log-10 = Log de base 10
more-ts-log-natural = Log natural
more-ts-forecast-exact = Exata, pelo filtro de Kalman
more-ts-forecast-cls = Mínimos quadrados condicionais
more-ts-forecast-autoinit = Mínimos quadrados condicionais, valores iniciais ajustados automaticamente
more-ts-apply-no = Não, um modelo novo
more-ts-apply-model = Seu modelo, estimado novamente
more-ts-apply-initial = Suas estimativas como valores iniciais
more-ts-apply-fit = Suas estimativas como estão
more-ts-autoregressive = Autorregressivo
more-ts-moving-average = Média móvel
more-ts-seasonal-autoregressive = Autorregressivo sazonal
more-ts-seasonal-moving-average = Média móvel sazonal
more-ts-set-dependent = defina a série dependente
more-ts-set-dependent-regressors = defina a série dependente que acompanha os regressores
more-ts-dependent-and-regressor = { $name } é ao mesmo tempo a série dependente e um regressor
more-ts-at-most-1000 = { $what }: use no máximo 1000
more-ts-what-ar = a ordem autorregressiva
more-ts-what-ma = a ordem da média móvel
more-ts-what-sar = a ordem autorregressiva sazonal
more-ts-what-sma = a ordem da média móvel sazonal
more-ts-lags-range = as defasagens de { $keyword } devem ser números inteiros de 1 a 1000
more-ts-what-marquardt = a maior constante de Marquardt
more-ts-what-ssq = a variação da soma dos quadrados (%)
more-ts-what-pareps = a variação das estimativas
more-ts-above-0-at-most = { $what }: use um valor maior que 0 e no máximo { $most }
more-ts-above-0 = { $what }: use um valor maior que 0
more-ts-dependent-series = Série dependente
more-ts-regressors = Regressores
more-ts-nonseasonal = Não sazonal
more-ts-seasonal = Sazonal
more-ts-seasonal-period = Período da parte sazonal
more-ts-constant = Constante
more-ts-transform-dependent = Transformar a dependente
more-ts-lags-to-fit = Defasagens a ajustar
more-ts-lags-note = Somente estas defasagens, separadas por espaços; vazio: todas as defasagens até a ordem
more-ts-criteria = Critérios
more-ts-marquardt = Maior constante de Marquardt
more-ts-stop-ssq = Parar quando a soma dos quadrados variar menos que (%)
more-ts-stop-estimates = Parar quando nenhuma estimativa variar mais que
more-ts-criteria-note = Variação ou nível vazio: a configuração de TSET
more-ts-fitted-forecasts = Valores ajustados e previsões
more-ts-apply-arima = Aplicar o ARIMA anterior
more-ts-apply-note = O que você definir aqui substitui as configurações dele; o resto é mantido

## Time ranges

more-ts-forecast-note = A suavização exponencial e o ARIMA fazem previsões para estes casos. Quando salvam variáveis, casos além do fim do arquivo são adicionados para guardar as previsões.
more-ts-use-note = Os procedimentos de séries temporais seguintes usam somente estes casos; os demais permanecem no arquivo, a menos que você os exclua.
more-ts-range-by = Informar o intervalo por
more-ts-case-numbers = Números dos casos
more-ts-dates = Datas
more-ts-dates-need = Datas exigem variáveis de data: Dados > Definir datas
more-ts-start = Início
more-ts-end = Fim
more-ts-date-needs = Uma data precisa de { $unit }; as partes seguintes podem ficar vazias
more-ts-start-case = Caso inicial
more-ts-end-case = Caso final
more-ts-predict-empty = Início vazio: logo após o período histórico (USE). Fim vazio: o último caso.
more-ts-use-empty = Início vazio: o primeiro caso. Fim vazio: o último caso. Ambos vazios: todos os casos.
more-ts-delete-outside = Excluir os casos fora do intervalo
more-ts-what-start-unit = { $unit } do início
more-ts-what-end-unit = { $unit } do fim
more-ts-start-needs = o início precisa de { $unit }
more-ts-end-needs = o fim precisa de { $unit }
more-ts-no-dates = os dados não têm variáveis de data: defina as datas antes
more-ts-end-before-start = o fim vem antes do início
more-ts-what-first-case = o primeiro caso
more-ts-what-last-case = o último caso
more-ts-last-before-first = o último caso vem antes do primeiro
more-ts-first-at-most = o primeiro caso deve ser no máximo { $cases }

## Sequence charts and case plots

more-ts-case-labels = Rótulos dos casos
more-ts-case-labels-note = Vazio: TSET ID, as variáveis de data ou os números dos casos
more-ts-mark = Marcar onde esta variável muda
more-ts-format = Formato
more-ts-choices-depend = As opções dependem do número de séries
more-ts-fill-left = Preencher a área à esquerda da linha
more-ts-fill-under = Preencher a área sob a linha
more-ts-reference-line = Linha de referência
more-ts-ref-none = Nenhuma
more-ts-at-mean = Na média
more-ts-at = Em
more-ts-several-series = Várias séries
more-ts-join-none = Cada série separada
more-ts-join = Unir os valores de cada caso
more-ts-hilo = Somente o maior e o menor de cada caso
more-ts-hilo-count = o maior e o menor são mostrados para duas ou três séries
more-ts-what-reference = o valor de referência
more-ts-apply-chart = Aplicar o gráfico anterior deste tipo
