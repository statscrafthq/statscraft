# More dialogs, part ts (filled by key; see dialogs-more.ftl for the shared ones).

## Window titles

more-ts-title-auto = Autocorrelaciones
more-ts-title-cross = Correlaciones cruzadas
more-ts-title-season = Descomposición estacional
more-ts-title-create = Crear serie temporal
more-ts-title-options = Opciones de series temporales
more-ts-title-dates = Definir fechas
more-ts-title-smoothing = Suavizado exponencial
more-ts-title-forecast = Período de previsión
more-ts-title-range = Seleccionar casos por intervalo de tiempo
more-ts-title-case-plots = Gráficos de casos
more-ts-title-sequence = Gráficos de secuencia
more-ts-title-spectra = Análisis espectral
more-ts-title-areg = Autorregresión
more-ts-title-2sls = Mínimos cuadrados en dos etapas
more-ts-title-tsmodel = Crear modelos
more-ts-title-tsapply = Aplicar modelos

## Autocorrelations and cross-correlations

more-ts-autocorrelations = Autocorrelaciones
more-ts-partial = Autocorrelaciones parciales
more-ts-both = Ambas
more-ts-series = Series
more-ts-paired = Cada serie se empareja con cada una de las siguientes
more-ts-show = Mostrar
more-ts-most-lags = Máximo de retardos
more-ts-empty-tset-7 = Vacío: el valor de TSET, al principio 7
more-ts-empty-tset-16 = Vacío: el valor de TSET, al principio 16
more-ts-se-autocorrelations = Errores estándar de las autocorrelaciones
more-ts-independence = Independencia (ruido blanco)
more-ts-bartlett-ma = Bartlett (media móvil)
more-ts-transform = Transformar
more-ts-natural-log-before = Logaritmo natural (antes de diferenciar)
more-ts-difference-degree = Diferencia, grado
more-ts-seasonal-difference-degree = Diferencia estacional, grado
more-ts-period-lower = período
more-ts-empty-period-tset = Un período vacío toma TSET PERIOD o las variables de fecha
more-ts-what-max-lag = el máximo de retardos
more-ts-what-diff = el grado de diferenciación
more-ts-what-sdiff = el grado de diferenciación estacional
more-ts-what-period = el período
more-ts-two-series = añada al menos dos series

## Seasonal decomposition

more-ts-additive = Aditivo
more-ts-multiplicative = Multiplicativo
more-ts-ma-even = Media móvil para un período par
more-ts-ma-plus-one = Sobre el período más 1, con medio peso en ambos extremos
more-ts-ma-equal = Sobre el período, con pesos iguales
more-ts-period = Período
more-ts-empty-tset-period = Vacío: TSET PERIOD o las variables de fecha

## Create time series

more-ts-new-series = Series nuevas
more-ts-none-yet = ninguna todavía: elija series, escoja una función y añádalas
more-ts-names-blanks = Los nombres se separan con espacios: FFT crea dos, un intervalo de retardos crea uno por orden
more-ts-add-picked = Añadir las series elegidas
more-ts-pick-pairs = Elija las partes real e imaginaria por pares
more-ts-fn-csum = Suma acumulada
more-ts-fn-diff = Diferencia
more-ts-fn-sdiff = Diferencia estacional
more-ts-fn-lag = Retardo
more-ts-fn-lead = Adelanto
more-ts-fn-ma = Media móvil centrada
more-ts-fn-rmed = Mediana móvil
more-ts-fn-pma = Media móvil previa
more-ts-fn-t4253h = Suavizado (T4253H)
more-ts-fn-fft = Transformada rápida de Fourier
more-ts-fn-ifft = Transformada inversa de Fourier
more-ts-order = Orden
more-ts-last-order = Último orden
more-ts-span = Amplitud
more-ts-min-span = Amplitud mínima
more-ts-what-fn-part = el campo { $part } de { $function }
more-ts-type-what = escriba { $what }
more-ts-at-least-order = { $what } debe ser al menos el orden
more-ts-at-most-span = { $what } debe ser como máximo la amplitud
more-ts-give-names =
    { $function } de { $series } crea { $count } { $count ->
        [one] serie
       *[other] series
    }: indique { $count } { $count ->
        [one] nombre nuevo
       *[other] nombres nuevos
    }
more-ts-cannot-name = { $name } no puede ser el nombre de una variable
more-ts-already-variable = { $name } ya es una variable
more-ts-given-twice = { $name } se indica dos veces
more-ts-one-new-series = añada al menos una serie nueva

## Time series options

more-ts-newvar-current = Guardarlas, reemplazando las del último procedimiento
more-ts-newvar-none = No guardarlas
more-ts-newvar-all = Guardarlas, conservando las anteriores
more-ts-print-default = Predeterminada
more-ts-print-brief = Breve
more-ts-print-detailed = Detallada
more-ts-what-most-new = el máximo de variables nuevas
more-ts-what-most-auto = el máximo de retardos de autocorrelación
more-ts-what-most-cross = el máximo de retardos de correlación cruzada
more-ts-change-setting = cambie un valor, o parta de los valores predeterminados
more-ts-only-changed = Solo se escriben los valores que usted cambie; los demás conservan los de la sesión
more-ts-reset-first = Antes, devolver cada valor a su valor inicial
more-ts-new-variables = Variables nuevas
more-ts-most-new-vars = Máximo de variables nuevas por procedimiento
more-ts-most-auto-lags = Máximo de retardos de autocorrelación
more-ts-most-cross-lags = Máximo de retardos de correlación cruzada
more-ts-confidence = Nivel de confianza (%)
more-ts-bartlett-se = Errores estándar de Bartlett para las autocorrelaciones

## Define dates

more-ts-year = Año
more-ts-quarter = Trimestre
more-ts-month = Mes
more-ts-week = Semana
more-ts-day = Día
more-ts-hour = Hora
more-ts-minute = Minuto
more-ts-second = Segundo
more-ts-cycle = Ciclo
more-ts-observation = Observación
more-ts-unit-obs = obs
more-ts-cases-are = Los casos son
more-ts-cases-years = Años
more-ts-cases-years-quarters = Años, trimestres
more-ts-cases-years-months = Años, meses
more-ts-cases-years-quarters-months = Años, trimestres, meses
more-ts-cases-days = Días
more-ts-cases-weeks-days = Semanas, días
more-ts-cases-weeks-workdays-5 = Semanas, días laborables (5)
more-ts-cases-weeks-workdays-6 = Semanas, días laborables (6)
more-ts-cases-hours = Horas
more-ts-cases-days-hours = Días, horas
more-ts-cases-days-workhours = Días, horas laborables (8)
more-ts-cases-weeks-days-hours = Semanas, días, horas
more-ts-cases-weeks-workdays-hours = Semanas, días laborables (5), horas (8)
more-ts-cases-minutes = Minutos
more-ts-cases-hours-minutes = Horas, minutos
more-ts-cases-days-hours-minutes = Días, horas, minutos
more-ts-cases-seconds = Segundos
more-ts-cases-minutes-seconds = Minutos, segundos
more-ts-cases-hours-minutes-seconds = Horas, minutos, segundos
more-ts-cases-cycles = Ciclos de un período que usted elija
more-ts-first-case = Primer caso
more-ts-obs-per-cycle = Observaciones por ciclo
more-ts-dates-note = Vacío: el primer valor de su clase. Las variables de fecha anteriores se reemplazan.
more-ts-what-cycle-period = el período del ciclo
more-ts-type-cycle-period = escriba el período del ciclo
more-ts-what-first = el primer valor de { $part }
more-ts-from-to = { $what } debe ir de { $low } a { $high }

## Exponential smoothing

more-ts-needs-period = un modelo estacional necesita un período: escríbalo, o defina antes las fechas
more-ts-model-nn = Simple: sin tendencia ni estación
more-ts-model-na = Sin tendencia, estación aditiva
more-ts-model-nm = Sin tendencia, estación multiplicativa
more-ts-model-ln = Holt: tendencia lineal, sin estación
more-ts-model-la = Tendencia lineal, estación aditiva
more-ts-model-lm = Winters: tendencia lineal, estación multiplicativa
more-ts-model-en = Tendencia exponencial, sin estación
more-ts-model-ea = Tendencia exponencial, estación aditiva
more-ts-model-em = Tendencia exponencial, estación multiplicativa
more-ts-model-dn = Tendencia amortiguada, sin estación
more-ts-model-da = Tendencia amortiguada, estación aditiva
more-ts-model-dm = Tendencia amortiguada, estación multiplicativa
more-ts-level = Nivel
more-ts-trend = Tendencia
more-ts-season = Estación
more-ts-trend-damping = Amortiguación de la tendencia
more-ts-param-open = { $name } debe ser mayor que 0 y menor que 1
more-ts-param-closed = { $name } debe ir de 0 a 1
more-ts-what-grid = la rejilla de { $name }
more-ts-grid-all-or-none = indique el inicio, el final y el paso de { $what }, o ninguno de ellos
more-ts-what-grid-start = el inicio de { $what }
more-ts-what-grid-end = el final de { $what }
more-ts-what-grid-step = el paso de { $what }
more-ts-grid-open = { $what } debe empezar y terminar por encima de 0 y por debajo de 1
more-ts-grid-closed = { $what } debe empezar y terminar entre 0 y 1
more-ts-grid-order = { $what } debe terminar en un valor igual o mayor que su inicio
more-ts-grid-step = el paso de { $what } debe ser mayor que 0 y como máximo su final menos su inicio
more-ts-alpha-em = ALPHA debe ser mayor que 0 en el modelo exponencial multiplicativo
more-ts-what-start-level = el nivel inicial
more-ts-what-start-trend = la tendencia inicial
more-ts-factor-count = indique { $period } factores estacionales, uno para cada caso del período
more-ts-factors-positive = los factores estacionales multiplicativos deben ser mayores que 0
more-ts-factors-form = los factores estacionales son números, o el nombre de una variable
more-ts-not-variable = { $name } no es una variable
more-ts-initial-factors = Factores estacionales iniciales
more-ts-factors-note = Vacío: se calculan a partir de la serie. Si no, un número por cada caso del período, o una variable que los contenga, como una que SEASON haya guardado
more-ts-smoothing-parameters = Parámetros de suavizado
more-ts-parameters-note = El modelo usa solo los parámetros mostrados. Una rejilla con campos vacíos toma su propio intervalo.
more-ts-start-level = Nivel inicial
more-ts-and-trend = y tendencia
more-ts-off-computed = Desactivado: se calcula a partir de los primeros casos
more-ts-apply-smoothing = Aplicar el suavizado exponencial anterior
more-ts-value = Valor
more-ts-grid-from = Rejilla desde
more-ts-to = hasta
more-ts-by = con paso

## ARIMA and autoregression

more-ts-constant-tset = Según TSET (al principio incluida)
more-ts-constant-in = Incluida
more-ts-constant-out = Omitida
more-ts-log-none = Ninguna
more-ts-log-10 = Logaritmo en base 10
more-ts-log-natural = Logaritmo natural
more-ts-forecast-exact = Exacto, con el filtro de Kalman
more-ts-forecast-cls = Mínimos cuadrados condicionales
more-ts-forecast-autoinit = Mínimos cuadrados condicionales, los primeros valores se ajustan por sí mismos
more-ts-apply-no = No, un modelo nuevo
more-ts-apply-model = Su modelo, estimado de nuevo
more-ts-apply-initial = Sus estimaciones como valores iniciales
more-ts-apply-fit = Sus estimaciones tal como están
more-ts-autoregressive = Autorregresivo
more-ts-moving-average = Media móvil
more-ts-seasonal-autoregressive = Autorregresivo estacional
more-ts-seasonal-moving-average = Media móvil estacional
more-ts-set-dependent = indique la serie dependiente
more-ts-set-dependent-regressors = indique la serie dependiente que acompañe a los regresores
more-ts-dependent-and-regressor = { $name } es a la vez la serie dependiente y un regresor
more-ts-at-most-1000 = { $what } debe ser como máximo 1000
more-ts-what-ar = el orden autorregresivo
more-ts-what-ma = el orden de la media móvil
more-ts-what-sar = el orden autorregresivo estacional
more-ts-what-sma = el orden de la media móvil estacional
more-ts-lags-range = los retardos de { $keyword } deben ser números enteros de 1 a 1000
more-ts-what-marquardt = la mayor constante de Marquardt
more-ts-what-ssq = el cambio en la suma de cuadrados (%)
more-ts-what-pareps = el cambio en las estimaciones
more-ts-above-0-at-most = { $what } debe ser mayor que 0 y como máximo { $most }
more-ts-above-0 = { $what } debe ser mayor que 0
more-ts-dependent-series = Serie dependiente
more-ts-regressors = Regresores
more-ts-nonseasonal = No estacional
more-ts-seasonal = Estacional
more-ts-seasonal-period = Período de la parte estacional
more-ts-constant = Constante
more-ts-transform-dependent = Transformar la dependiente
more-ts-lags-to-fit = Retardos que ajustar
more-ts-lags-note = Solo estos retardos, separados por espacios; vacío: todos los retardos hasta el orden
more-ts-criteria = Criterios
more-ts-marquardt = Mayor constante de Marquardt
more-ts-stop-ssq = Detener cuando la suma de cuadrados cambie menos de (%)
more-ts-stop-estimates = Detener cuando ninguna estimación cambie en
more-ts-criteria-note = Cambio o nivel vacío: el valor de TSET
more-ts-fitted-forecasts = Valores ajustados y previsiones
more-ts-apply-arima = Aplicar el ARIMA anterior
more-ts-apply-note = Lo que defina aquí reemplaza sus valores; el resto se conserva

## Time ranges

more-ts-forecast-note = El suavizado exponencial y ARIMA prevén estos casos. Si guardan variables, se añaden casos tras el final del archivo para contener las previsiones.
more-ts-use-note = Los procedimientos de series temporales que sigan usan solo estos casos; los demás permanecen en el archivo salvo que usted los elimine.
more-ts-range-by = Indicar el intervalo por
more-ts-case-numbers = Números de caso
more-ts-dates = Fechas
more-ts-dates-need = Las fechas necesitan variables de fecha: Datos > Definir fechas
more-ts-start = Inicio
more-ts-end = Final
more-ts-date-needs = Una fecha necesita su { $unit }; las partes siguientes pueden quedar vacías
more-ts-start-case = Caso inicial
more-ts-end-case = Caso final
more-ts-predict-empty = Inicio vacío: justo después del período histórico (USE). Final vacío: el último caso.
more-ts-use-empty = Inicio vacío: el primer caso. Final vacío: el último caso. Ambos vacíos: todos los casos.
more-ts-delete-outside = Eliminar los casos fuera del intervalo
more-ts-what-start-unit = el campo { $unit } del inicio
more-ts-what-end-unit = el campo { $unit } del final
more-ts-start-needs = el inicio necesita el campo { $unit }
more-ts-end-needs = el final necesita el campo { $unit }
more-ts-no-dates = los datos no tienen variables de fecha: defina antes las fechas
more-ts-end-before-start = el final es anterior al inicio
more-ts-what-first-case = el primer caso
more-ts-what-last-case = el último caso
more-ts-last-before-first = el último caso es anterior al primero
more-ts-first-at-most = el primer caso debe ser como máximo { $cases }

## Sequence charts and case plots

more-ts-case-labels = Etiquetas de caso
more-ts-case-labels-note = Vacío: TSET ID, las variables de fecha o los números de caso
more-ts-mark = Marcar dónde cambia esta variable
more-ts-format = Formato
more-ts-choices-depend = Las opciones dependen del número de series
more-ts-fill-left = Rellenar el área a la izquierda de la línea
more-ts-fill-under = Rellenar el área bajo la línea
more-ts-reference-line = Línea de referencia
more-ts-ref-none = Ninguna
more-ts-at-mean = En la media
more-ts-at = En
more-ts-several-series = Varias series
more-ts-join-none = Cada serie por separado
more-ts-join = Unir los valores de cada caso
more-ts-hilo = Solo el más alto y el más bajo de cada caso
more-ts-hilo-count = el más alto y el más bajo se muestran para dos o tres series
more-ts-what-reference = el valor de referencia
more-ts-apply-chart = Aplicar el gráfico anterior de este tipo
