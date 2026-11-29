# More dialogs, part conj (filled by key; see dialogs-more.ftl for the shared ones).
# Conjoint, neural networks, correspondence, categorical regression and PCA, multiple correspondence.

## Conjoint: titles and messages

more-conj-title-generate = Generar diseño ortogonal
more-conj-title-display = Mostrar diseño ortogonal
more-conj-title-conjoint = Análisis conjunto
more-conj-give-name = el { $what } necesita un nombre
more-conj-bad-factor-name = { $name } no puede ser el nombre de un factor
more-conj-factor-n = factor { $n }
more-conj-named-twice = { $name } tiene el nombre repetido
more-conj-levels-count = { $name } necesita de 2 a 9 niveles
more-conj-level-number = el nivel { $n } de { $name } necesita un número
more-conj-level-twice = { $name } tiene el nivel { $value } repetido
more-conj-too-many-levels = los factores tienen más de 90 niveles en total
more-conj-what-minimum-cases = el número mínimo de casos
more-conj-what-holdout-cases = el número de casos de reserva
more-conj-what-minimum = el mínimo
more-conj-what-holdout = el recuento de reserva
more-conj-more-than-combinations = { $what } supera las { $full } combinaciones de los niveles
more-conj-what-seed = la semilla
more-conj-seed-max = la semilla debe ser como máximo 1999999999
more-conj-choose-plan-out = elija el archivo del plan
more-conj-active-not-factors = las variables de los datos activos no son estos factores: reemplácelos o guarde en un archivo
more-conj-give-responses = indique las variables de respuesta
more-conj-not-variable-name = { $name } no es un nombre de variable
more-conj-choose-plan-file = elija el archivo del plan
more-conj-choose-data-file = elija el archivo de datos
more-conj-active-both = los datos activos no pueden ser a la vez el plan y las respuestas: use un archivo para uno de ellos
more-conj-not-factor-name = { $name } no es un nombre de factor
more-conj-listed-twice = { $name } aparece dos veces en la lista
more-conj-not-in-plan = { $name } no es un factor del plan
more-conj-ideal-levels = { $name } tiene { $levels } niveles; IDEAL y ANTIIDEAL necesitan al menos tres

## Conjoint: choices

more-conj-replace-active = Reemplazar los datos activos
more-conj-save-file = Guardar en un archivo de datos
more-conj-add-active = Añadir a los datos activos (sus variables deben ser estos factores)
more-conj-format-list = Una lista de los perfiles
more-conj-format-card = Una tarjeta por cada perfil
more-conj-format-both = La lista y las tarjetas
more-conj-record-score = Una puntuación por cada perfil (más alta es mejor)
more-conj-record-rank = Un rango por cada perfil (1 es el mejor)
more-conj-record-sequence = Los números de perfil, del mejor al peor
more-conj-model-discrete = Discreto: una utilidad por cada nivel
more-conj-model-linear = Lineal: la utilidad sube o baja con el valor
more-conj-model-ideal = Punto ideal: lo mejor está en un valor intermedio
more-conj-model-antiideal = Punto antiideal: lo peor está en un valor intermedio
more-conj-direction-none = Sin expectativa
more-conj-direction-more = Más es mejor
more-conj-direction-less = Menos es mejor
more-conj-print-all = Análisis y simulaciones
more-conj-print-analysis = Solo análisis
more-conj-print-simulation = Solo simulaciones
more-conj-print-none = Nada
more-conj-plot-none = Sin gráficos
more-conj-plot-summary = Gráficos del grupo
more-conj-plot-subject = Gráficos de cada sujeto
more-conj-plot-all = Ambos

## Conjoint: dialog

more-conj-active-data = Los datos activos
more-conj-a-data-file = Un archivo de datos
more-conj-factor-of = Factor { $n } de { $count }
more-conj-previous = Anterior
more-conj-next = Siguiente
more-conj-new-factor = Nuevo factor
more-conj-remove-factor = Quitar factor
more-conj-name = Nombre
more-conj-label = Etiqueta
more-conj-levels-hint = Niveles: un número y, si lo desea, una etiqueta para mostrarlo
more-conj-value = Valor
more-conj-remove-level = Quitar el nivel
more-conj-add-level = Añadir nivel
more-conj-plan = Plan
more-conj-fewest-profiles = Mínimo de perfiles
more-conj-fewest-hint = Vacío crea el plan equilibrado más pequeño; se crean más perfiles cuando el plan puede tenerlos
more-conj-holdout-profiles = Perfiles de reserva
more-conj-mix-holdouts = Mezclar los perfiles de reserva con los del plan
more-conj-random-seed = Semilla aleatoria
more-conj-seed-hint = Vacío usa la semilla de la sesión; la misma semilla crea de nuevo el mismo plan
more-conj-put-plan = Colocar el plan
more-conj-file = Archivo
more-conj-display-hint = Muestra los perfiles de los datos activos, de un plan creado con Generar o escrito a mano
more-conj-display-factors = Factores (vacío muestra todos los factores)
more-conj-format = Formato
more-conj-title-lines = Título (una línea cada uno)
more-conj-footer-lines = Pie (una línea cada uno)
more-conj-card-hint = En una tarjeta, )CARD en una línea se sustituye por el número del perfil
more-conj-cards-file = Escribir las tarjetas en un archivo de texto en lugar de mostrarlas (opcional)
more-conj-text-file = Archivo de texto
more-conj-responses-in = Las respuestas están en
more-conj-how-recorded = Cómo se registran las respuestas
more-conj-response-variables = Variables de respuesta
more-conj-responses-hint = Una por cada perfil del plan que se valora, en el orden del plan; se admite TO
more-conj-subject = Variable de sujeto (opcional)
more-conj-subject-hint = Los casos consecutivos con un mismo valor son un sujeto; sin ella, todos los casos son uno
more-conj-left-out-discrete = Un factor omitido se analiza como discreto
more-conj-add-plan-factors = Añadir los factores del plan
more-conj-remove = Quitar
more-conj-print = Imprimir
more-conj-summary-only = Solo las tablas del grupo, no las de cada sujeto
more-conj-utilities = Guardar las utilidades de cada sujeto en un archivo de datos (opcional)
more-conj-add-picked = Añadir las elegidas

## Neural networks: choices

more-nn-level-data = Según los datos
more-nn-standardized = Estandarizado
more-nn-normalized = Normalizado (0 a 1)
more-nn-adjnormalized = Normalizado ajustado (-1 a 1)
more-nn-none = Ninguno
more-nn-default = Predeterminado
more-nn-network-info = Información de la red
more-nn-model-summary = Resumen del modelo
more-nn-classification = Clasificación
more-nn-parameter-estimates = Estimaciones de los parámetros
more-nn-importance = Importancia de las variables
more-nn-network-diagram = Diagrama de la red
more-nn-predicted-by-observed = Pronosticado por observado
more-nn-residual-by-predicted = Residuo por pronosticado
more-nn-roc = Curva ROC
more-nn-gain = Ganancias acumuladas
more-nn-lift = Elevación
more-nn-tanh = Tangente hiperbólica
more-nn-sigmoid = Sigmoide
more-nn-default-dependents = Predeterminado para las dependientes
more-nn-identity = Identidad
more-nn-softmax = Softmax
more-nn-batch = Por lotes
more-nn-online = En línea
more-nn-minibatch = Minilotes
more-nn-default-training = Predeterminado para el tipo de entrenamiento
more-nn-gradient-descent = Descenso del gradiente
more-nn-scaled-conjugate = Gradiente conjugado escalado
more-nn-nrbf = Función de base radial normalizada
more-nn-orbf = Función de base radial ordinaria

## Neural networks: messages

more-nn-bad-name = { $name } no puede ser el nombre de { $what }
more-nn-need-dependent = añada al menos una variable dependiente
more-nn-need-predictor = añada al menos un factor o una covariable
more-nn-two-roles = { $name } tiene dos funciones; déjela en una sola
more-nn-dependents = Variables dependientes
more-nn-give = indique { $what }
more-nn-what-training = la proporción de entrenamiento
more-nn-what-testing = la proporción de prueba
more-nn-what-holdout = la proporción de reserva
more-nn-what-predicted = un valor pronosticado
more-nn-what-pseudoprob = una seudoprobabilidad
more-nn-what-fewest-units = el mínimo de unidades
more-nn-what-most-units = el máximo de unidades
more-nn-units-order = el mínimo de unidades debe ser menor que el máximo
more-nn-what-units = el número de unidades
more-nn-give-layer-units = indique el número de unidades de cada capa
more-nn-online-gradient = el entrenamiento en línea y por minilotes usa el descenso del gradiente
more-nn-what-batch = el tamaño del minilote
more-nn-what-steps = los pasos sin mejora
more-nn-what-time = el límite de tiempo
more-nn-what-passes = el máximo de pasadas
more-nn-units-above = el mínimo de unidades supera al máximo
more-nn-give-units = indique el número de unidades
more-nn-what-overlap = el solapamiento
more-nn-overlap-positive = el solapamiento debe ser mayor que 0

## Neural networks: dialog

more-nn-dependents-are = Las dependientes son
more-nn-rescaling = Reescalamiento
more-nn-scale-dependents = Escalar las dependientes
more-nn-random-training = Al azar, entrenamiento
more-nn-testing = prueba
more-nn-holdout = reserva
more-nn-by-variable = Según una variable (mayor que 0 entrena, 0 prueba, menor que 0 reserva)
more-nn-tables = Tablas
more-nn-charts = Gráficos
more-nn-predicted = Valor o categoría pronosticados
more-nn-names = Nombres, uno por dependiente
more-nn-names-hint = Si se deja vacío, los nombres son los propios del comando
more-nn-pseudoprob = Seudoprobabilidades de las dependientes categóricas
more-nn-roots = Raíces de nombre, una por dependiente
more-nn-architecture = Arquitectura
more-nn-units-from = Elegir las unidades de una capa, de
more-two-to = a
more-nn-set-layers = Definir las capas yo mismo
more-nn-hidden-layers = Capas ocultas
more-nn-auto-units = Dejar que el comando elija las unidades
more-nn-units-layer-1 = Unidades en la capa 1
more-nn-layer-2 = capa 2
more-nn-hidden-units = Unidades ocultas
more-nn-output-units = Unidades de salida
more-nn-training = Entrenamiento
more-nn-batch-size = Tamaño del minilote
more-nn-batch-hint = Si se deja vacío, el tamaño se elige según el número de casos
more-nn-optimization = Optimización
more-nn-stop-after = Detener tras
more-nn-steps = pasos sin un nuevo error mínimo
more-nn-minutes = minutos (vacío: sin límite de tiempo)
more-nn-passes = pasadas por los datos (vacío: según el número de ponderaciones)
more-nn-search-units = Buscar el número de unidades, de
more-nn-search-hint = Deje ambos vacíos para que el comando fije los límites
more-nn-fixed-units = Número fijo de unidades
more-nn-overlap = Solapamiento de las unidades (vacío: automático)

## Correspondence: choices

more-corr-chi-square = Chi-cuadrado
more-corr-euclid-both = Euclídea, sin las medias de filas y columnas
more-corr-euclid-row = Euclídea, sin las medias de filas
more-corr-euclid-column = Euclídea, sin las medias de columnas
more-corr-euclid-row-totals = Euclídea, totales de fila iguales, sin las medias de filas
more-corr-euclid-column-totals = Euclídea, totales de columna iguales, sin las medias de columnas
more-corr-symmetrical = Simétrica
more-corr-principal = Principal
more-corr-row-principal = Principal por filas
more-corr-column-principal = Principal por columnas
more-corr-custom = Valor personalizado
more-corr-table = Tabla de correspondencias
more-corr-row-profiles = Perfiles de fila
more-corr-column-profiles = Perfiles de columna
more-corr-row-overview = Resumen de los puntos de fila
more-corr-column-overview = Resumen de los puntos de columna
more-corr-row-confidence = Confianza de los puntos de fila
more-corr-column-confidence = Confianza de los puntos de columna
more-corr-row-points = Puntos de fila
more-corr-column-points = Puntos de columna
more-corr-row-transformed = Categorías de fila transformadas
more-corr-column-transformed = Categorías de columna transformadas

## Correspondence: messages

more-corr-give-smallest = indique el valor de categoría más pequeño de { $name }
more-corr-smallest-whole = el valor de categoría más pequeño de { $name } debe ser un número entero
more-corr-give-largest = indique el valor de categoría más grande de { $name }
more-corr-largest-whole = el valor de categoría más grande de { $name } debe ser un número entero
more-corr-smallest-above = el valor de categoría más pequeño de { $name } supera al más grande
more-corr-too-many = el rango de { $name } contiene más de 10000 categorías
more-corr-supplementary-many = { $name } tiene más de 200 categorías suplementarias
more-corr-equal-many = { $name } tiene más de 200 categorías en grupos iguales
more-corr-group-two = el grupo igual { $group } de { $name } necesita al menos dos categorías
more-corr-two-active = { $name } necesita al menos dos categorías activas (un grupo igual cuenta como una)
more-corr-choose-row = elija la variable de fila
more-corr-choose-column = elija la variable de columna
more-corr-string = { $name } es una cadena; el comando necesita números
more-corr-both = { $name } no puede ser a la vez la variable de fila y la de columna
more-corr-dimensions-below = el número de dimensiones debe ser menor que 1000000000
more-corr-what-normalization = el valor de normalización
more-corr-normalization-range = el valor de normalización va de -1 a 1
more-corr-what-permuted = las dimensiones de las tablas permutadas
more-corr-permuted-below = las dimensiones de las tablas permutadas deben ser menores que 1000000000
more-corr-label-length = la longitud de la etiqueta es un número entero de 0 o más
more-corr-range-two = representar un rango de dimensiones necesita al menos dos
more-corr-what-first = la primera dimensión representada
more-corr-first-below = la primera dimensión representada debe ser menor que el número de dimensiones ({ $dims })
more-corr-what-last = la última dimensión representada
more-corr-last-range = la última dimensión representada debe ser mayor que la primera y como máximo { $dims }

## Correspondence: dialog

more-corr-row-variable = Variable de fila
more-corr-column-variable = Variable de columna
more-corr-row-categories = Categorías de fila
more-corr-column-categories = Categorías de columna
more-corr-dimensions = Dimensiones de la solución
more-corr-distance = Distancia
more-corr-normalization = Normalización
more-corr-custom-hint = Un valor personalizado va de -1 (principal por columnas) a 1 (principal por filas)
more-corr-permuted = Tablas permutadas, hasta la dimensión
more-corr-not-principal = No se dibuja con la normalización principal
more-corr-longest-label = Etiqueta más larga, vacío para etiquetas completas
more-corr-only-dimensions = Solo las dimensiones de
more-corr-to = a
more-corr-last-hint = Una última dimensión vacía representa hasta la más alta
more-corr-range-from = Rango de
more-corr-choose-first = Elija primero la variable e indique su rango
more-corr-give-range = Indique el valor de categoría más pequeño y el más grande
more-corr-active = Activa
more-corr-supplementary = Suplementaria
more-corr-equal-group = Grupo igual { $group }

## Categorical PCA: choices

more-catpca-spline-ordinal = Spline ordinal
more-catpca-spline-nominal = Spline nominal
more-catpca-multiple-nominal = Nominal múltiple
more-catpca-numeric = Numérico
more-catpca-own-start = El inicio propio del comando
more-catpca-start-file = Iniciar desde un archivo
more-catpca-fixed-file = Fija según un archivo
more-catpca-rotation-none = Ninguna
more-catpca-direct-oblimin = Oblimin directo
more-catpca-corr-quantified = Correlaciones de las variables cuantificadas
more-catpca-descriptives = Descriptivos
more-catpca-loadings = Saturaciones de componentes
more-catpca-corr-original = Correlaciones de las variables originales
more-catpca-quantifications = Cuantificaciones de categorías
more-catpca-vaf = Varianza explicada
more-catpca-object-points = Puntos de objeto
more-catpca-category-points = Puntos de categoría
more-catpca-joint-category-points = Puntos de categoría conjuntos
more-catpca-transformations = Transformaciones
more-catpca-residuals = Residuos
more-catpca-biplot = Biplot
more-catpca-triplot = Triplot
more-catpca-projected-centroids = Centroides proyectados
more-catpca-quantified-variables = Variables cuantificadas
more-catpca-approximations = Aproximaciones
more-catpca-recoded-data = Datos recodificados

## Categorical PCA: messages

more-catpca-what-degree = el grado del spline de { $name }
more-catpca-degree-range = el grado del spline de { $name } va de 1 a { $most }
more-catpca-what-knots = los nodos interiores de { $name }
more-catpca-fixed-no-cases = una configuración fija no admite casos suplementarios
more-catpca-fixed-no-variables = una configuración fija no admite variables suplementarias
more-catpca-choose-configuration = elija el archivo de configuración
more-catpca-fixed-scale = una configuración fija conserva su propia escala; deje la normalización en principal por variables
more-catpca-rotation-dimensions = una rotación necesita al menos dos dimensiones
more-catpca-rotation-variables = una rotación necesita dos variables activas que no sean nominales múltiples
more-catpca-what-kappa = el kappa de promax
more-catpca-kappa-range = el kappa de promax va de 1 a menos de 10000
more-catpca-what-delta = el delta de oblimin
more-catpca-delta-range = el delta de oblimin es como máximo 0.8
more-catpca-choose-projected = elija la variable cuyos centroides se proyectan
more-catpca-projected-onto = los centroides proyectados necesitan una variable que no sea nominal múltiple sobre la que proyectar

## Categorical PCA: dialog

more-catpca-analysis-variables = Variables de análisis
more-catpca-scaling-level = Nivel de escalamiento
more-catpca-degree = grado
more-catpca-knots = nodos
more-catpca-spline-hint = Un spline tiene un grado desde 1 y nodos interiores desde 0
more-catpca-labeling-variables = Variables de etiquetado (opcional)
more-catpca-labeling-hint = No se analizan; etiquetan los objetos o se listan junto a las puntuaciones de objeto
more-catpca-supplementary-cases = Casos suplementarios
more-catpca-cases-hint = Números de caso, rangos como 4-9; se colocan después del ajuste
more-catpca-configuration-file = Archivo de configuración
more-catpca-configuration-hint = Sus primeras variables numéricas dan las puntuaciones, una por dimensión y caso
more-catpca-rotation = Rotación
more-catpca-method = Método
more-catpca-rotation-hint = Kappa de promax de 1 a menos de 10000; delta de oblimin como máximo 0.8
more-catpca-kaiser = Normalización Kaiser
more-catpca-sort-loadings = Ordenar las saturaciones por tamaño
more-catpca-root-hint = Las variables nominales múltiples conservan 3 caracteres de la raíz de las variables cuantificadas
more-catpca-write-files = Escribir en archivos
more-catpca-not-independent = No se dibuja con la normalización independiente
more-catpca-biplot-centroids = Biplot con centroides en lugar de saturaciones
more-catpca-project-centroids = Proyectar los centroides de
more-catpca-choose = elegir
more-catpca-object-labels = Puntos de objeto etiquetados por (ninguna: números de caso)
more-catpca-loadings-of = Saturaciones de
more-catpca-onto = Sobre los vectores de
more-catpca-plot-of = { $plot } de
more-catpca-loading-centroids = Con centroides de las variables nominales múltiples
more-catpca-biplot-labels = Objetos del biplot etiquetados por (ninguna: números de caso)
more-catpca-triplot-labels = Objetos del triplot etiquetados por (ninguna: números de caso)
more-catpca-none-checked = Si no se marca ninguna variable, se representa cada variable que el gráfico puede mostrar
more-catpca-dimensions-hint = Solo las variables nominales múltiples tienen más de una dimensión que representar

## Categorical regression

more-catreg-leave-out = Excluir el caso
more-catreg-fill-mode = Rellenar con la moda
more-catreg-fill-category = Rellenar con una categoría adicional
more-catreg-numerical-first = Ajustar antes cada variable como numérica
more-catreg-standardized = Desde los códigos estandarizados
more-catreg-penalty-none = Ninguna
more-catreg-elastic-net = Red elástica
more-catreg-resample-none = Ninguno
more-catreg-cross-validation = Validación cruzada
more-catreg-model-summary = Resumen del modelo
more-catreg-coefficients = Coeficientes
more-catreg-anova = Análisis de varianza
more-catreg-corr-quantified = Correlaciones de los predictores cuantificados
more-catreg-corr-original = Correlaciones de los predictores originales
more-catreg-penalty-table = Tabla de penalizaciones (con una penalización)
more-catreg-predicted = Valores pronosticados
more-catreg-what-start = el valor inicial de la penalización { $penalty }
more-catreg-what-stop = el valor final de la penalización { $penalty }
more-catreg-what-step = el paso de la penalización { $penalty }
more-catreg-penalty-range = las penalizaciones { $penalty } necesitan 0 <= inicio <= fin y un paso positivo (0 solo cuando el fin es igual al inicio)
more-catreg-penalty-many = las penalizaciones { $penalty } tienen demasiados valores
more-catreg-set-dependent = defina la variable dependiente
more-catreg-add-independent = añada al menos una variable independiente
more-catreg-dependent-twice = { $name } no puede ser también una variable independiente
more-catreg-what-convergence = el criterio de convergencia
more-catreg-convergence-range = el criterio de convergencia va de 0.000001 a 0.1
more-catreg-what-folds = el número de pliegues
more-catreg-what-samples = el número de muestras
more-catreg-dependent = Variable dependiente
more-catreg-independents = Variables independientes
more-catreg-variable = Variable
more-catreg-recode = Recodificar
more-catreg-even-counts = recuentos iguales
more-catreg-width = anchura
more-catreg-codes-hint = Los códigos son números enteros desde 1; las fracciones se agrupan en 7 grupos salvo que se recodifiquen
more-catreg-stop-fit = Detener cuando el ajuste mejore menos de
more-catreg-convergence-hint = De 0.000001 a 0.1
more-catreg-start = Inicio
more-catreg-penalty = Penalización
more-catreg-penalties = Penalizaciones
more-catreg-range-hint = Cada valor desde el inicio hasta el fin según el paso crea un modelo
more-catreg-prediction-error = Error de predicción
more-catreg-folds = Pliegues
more-catreg-samples = Muestras
more-catreg-resample-hint = Vacío: 10 pliegues o 50 muestras
more-catreg-needs-penalty = La tabla de penalizaciones necesita una penalización
more-catreg-quantifications-of = Cuantificaciones de
more-catreg-none-checked = Si no se marca ninguna: todas las variables
more-catreg-residuals-predictors = Residuos de los predictores
more-catreg-coefficients-penalty = Coeficientes frente a la penalización
more-catreg-none-checked-list = Si no se marca ninguna en una lista: todas las variables
more-catreg-range-from = { $penalty }: de
more-catreg-by = según

## Multiple correspondence

more-mca-discrimination = Medidas de discriminación
more-mca-objects-centroids = Objetos y centroides
more-mca-biplot-centroids = Centroides del biplot de
more-mca-none-checked = Si no se marca ninguna variable, se representa cada variable de análisis
