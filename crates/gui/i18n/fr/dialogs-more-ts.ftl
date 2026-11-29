# More dialogs, part ts (filled by key; see dialogs-more.ftl for the shared ones).

## Window titles

more-ts-title-auto = Autocorrélations
more-ts-title-cross = Corrélations croisées
more-ts-title-season = Décomposition saisonnière
more-ts-title-create = Créer des séries temporelles
more-ts-title-options = Options des séries temporelles
more-ts-title-dates = Définir les dates
more-ts-title-smoothing = Lissage exponentiel
more-ts-title-forecast = Période de prévision
more-ts-title-range = Sélectionner des observations par période
more-ts-title-case-plots = Graphiques d'observations
more-ts-title-sequence = Graphiques séquentiels
more-ts-title-spectra = Analyse spectrale
more-ts-title-areg = Autorégression
more-ts-title-2sls = Moindres carrés à deux étapes
more-ts-title-tsmodel = Créer des modèles
more-ts-title-tsapply = Appliquer des modèles

## Autocorrelations and cross-correlations

more-ts-autocorrelations = Autocorrélations
more-ts-partial = Autocorrélations partielles
more-ts-both = Les deux
more-ts-series = Séries
more-ts-paired = Chaque série est appariée à chacune de celles qui la suivent
more-ts-show = Afficher
more-ts-most-lags = Décalages maximum
more-ts-empty-tset-7 = Vide : le paramètre TSET, au départ 7
more-ts-empty-tset-16 = Vide : le paramètre TSET, au départ 16
more-ts-se-autocorrelations = Erreurs standard des autocorrélations
more-ts-independence = Indépendance (bruit blanc)
more-ts-bartlett-ma = Bartlett (moyenne mobile)
more-ts-transform = Transformation
more-ts-natural-log-before = Log naturel (avant la différenciation)
more-ts-difference-degree = Différence, ordre
more-ts-seasonal-difference-degree = Différence saisonnière, ordre
more-ts-period-lower = période
more-ts-empty-period-tset = Une période vide prend TSET PERIOD ou les variables de date
more-ts-what-max-lag = le décalage maximal
more-ts-what-diff = l'ordre de différenciation
more-ts-what-sdiff = l'ordre de différenciation saisonnière
more-ts-what-period = la période
more-ts-two-series = ajoutez au moins deux séries

## Seasonal decomposition

more-ts-additive = Additif
more-ts-multiplicative = Multiplicatif
more-ts-ma-even = Moyenne mobile pour une période paire
more-ts-ma-plus-one = Sur la période plus 1, demi-poids aux deux extrémités
more-ts-ma-equal = Sur la période, poids égaux
more-ts-period = Période
more-ts-empty-tset-period = Vide : TSET PERIOD ou les variables de date

## Create time series

more-ts-new-series = Nouvelles séries
more-ts-none-yet = aucune pour l'instant : choisissez des séries et une fonction, puis ajoutez-les
more-ts-names-blanks = Les noms sont séparés par des espaces : FFT en crée deux, une plage de décalages en crée un par ordre
more-ts-add-picked = Ajouter les séries choisies
more-ts-pick-pairs = Choisissez les parties réelle et imaginaire par paires
more-ts-fn-csum = Total cumulé
more-ts-fn-diff = Différence
more-ts-fn-sdiff = Différence saisonnière
more-ts-fn-lag = Décalage
more-ts-fn-lead = Avance
more-ts-fn-ma = Moyenne mobile centrée
more-ts-fn-rmed = Médiane mobile
more-ts-fn-pma = Moyenne mobile antérieure
more-ts-fn-t4253h = Lissage (T4253H)
more-ts-fn-fft = Transformée de Fourier rapide
more-ts-fn-ifft = Transformée de Fourier inverse
more-ts-order = Ordre
more-ts-last-order = Dernier ordre
more-ts-span = Longueur
more-ts-min-span = Longueur minimale
more-ts-what-fn-part = le champ { $part } de { $function }
more-ts-type-what = saisissez { $what }
more-ts-at-least-order = { $what } : la valeur doit être au moins égale à l'ordre
more-ts-at-most-span = { $what } : la valeur doit être au plus égale à la longueur
more-ts-give-names =
    { $function } de { $series } crée { $count } { $count ->
        [one] série
       *[other] séries
    } : indiquez { $count } { $count ->
        [one] nouveau nom
       *[other] nouveaux noms
    }
more-ts-cannot-name = { $name } ne peut pas nommer une variable
more-ts-already-variable = { $name } est déjà une variable
more-ts-given-twice = { $name } est indiqué deux fois
more-ts-one-new-series = ajoutez au moins une nouvelle série

## Time series options

more-ts-newvar-current = Les enregistrer, en remplaçant celles de la dernière procédure
more-ts-newvar-none = Ne pas les enregistrer
more-ts-newvar-all = Les enregistrer, en gardant les précédentes
more-ts-print-default = Par défaut
more-ts-print-brief = Bref
more-ts-print-detailed = Détaillé
more-ts-what-most-new = le nombre maximal de nouvelles variables
more-ts-what-most-auto = le nombre maximal de décalages d'autocorrélation
more-ts-what-most-cross = le nombre maximal de décalages de corrélation croisée
more-ts-change-setting = modifiez un paramètre, ou repartez des valeurs par défaut
more-ts-only-changed = Seuls les paramètres que vous modifiez sont écrits ; les autres gardent leurs valeurs de session
more-ts-reset-first = Remettre d'abord chaque paramètre à sa valeur de départ
more-ts-new-variables = Nouvelles variables
more-ts-most-new-vars = Nombre maximal de nouvelles variables par procédure
more-ts-most-auto-lags = Nombre maximal de décalages d'autocorrélation
more-ts-most-cross-lags = Nombre maximal de décalages de corrélation croisée
more-ts-confidence = Niveau de confiance (%)
more-ts-bartlett-se = Erreurs standard de Bartlett pour les autocorrélations

## Define dates

more-ts-year = Année
more-ts-quarter = Trimestre
more-ts-month = Mois
more-ts-week = Semaine
more-ts-day = Jour
more-ts-hour = Heure
more-ts-minute = Minute
more-ts-second = Seconde
more-ts-cycle = Cycle
more-ts-observation = Observation
more-ts-unit-obs = obs.
more-ts-cases-are = Les observations sont
more-ts-cases-years = Années
more-ts-cases-years-quarters = Années, trimestres
more-ts-cases-years-months = Années, mois
more-ts-cases-years-quarters-months = Années, trimestres, mois
more-ts-cases-days = Jours
more-ts-cases-weeks-days = Semaines, jours
more-ts-cases-weeks-workdays-5 = Semaines, jours ouvrés (5)
more-ts-cases-weeks-workdays-6 = Semaines, jours ouvrés (6)
more-ts-cases-hours = Heures
more-ts-cases-days-hours = Jours, heures
more-ts-cases-days-workhours = Jours, heures ouvrées (8)
more-ts-cases-weeks-days-hours = Semaines, jours, heures
more-ts-cases-weeks-workdays-hours = Semaines, jours ouvrés (5), heures (8)
more-ts-cases-minutes = Minutes
more-ts-cases-hours-minutes = Heures, minutes
more-ts-cases-days-hours-minutes = Jours, heures, minutes
more-ts-cases-seconds = Secondes
more-ts-cases-minutes-seconds = Minutes, secondes
more-ts-cases-hours-minutes-seconds = Heures, minutes, secondes
more-ts-cases-cycles = Cycles d'une période de votre choix
more-ts-first-case = Première observation
more-ts-obs-per-cycle = Observations par cycle
more-ts-dates-note = Vide : la première valeur de son genre. Les variables de date précédentes sont remplacées.
more-ts-what-cycle-period = la période du cycle
more-ts-type-cycle-period = saisissez la période du cycle
more-ts-what-first = la première valeur de { $part }
more-ts-from-to = { $what } : la valeur doit aller de { $low } à { $high }

## Exponential smoothing

more-ts-needs-period = un modèle saisonnier exige une période : saisissez-la, ou définissez d'abord les dates
more-ts-model-nn = Simple : sans tendance ni saison
more-ts-model-na = Sans tendance, saison additive
more-ts-model-nm = Sans tendance, saison multiplicative
more-ts-model-ln = Holt : tendance linéaire, sans saison
more-ts-model-la = Tendance linéaire, saison additive
more-ts-model-lm = Winters : tendance linéaire, saison multiplicative
more-ts-model-en = Tendance exponentielle, sans saison
more-ts-model-ea = Tendance exponentielle, saison additive
more-ts-model-em = Tendance exponentielle, saison multiplicative
more-ts-model-dn = Tendance amortie, sans saison
more-ts-model-da = Tendance amortie, saison additive
more-ts-model-dm = Tendance amortie, saison multiplicative
more-ts-level = Niveau
more-ts-trend = Tendance
more-ts-season = Saison
more-ts-trend-damping = Amortissement de la tendance
more-ts-param-open = { $name } doit être supérieur à 0 et inférieur à 1
more-ts-param-closed = { $name } doit être compris entre 0 et 1
more-ts-what-grid = la grille de { $name }
more-ts-grid-all-or-none = { $what } : indiquez le début, la fin et le pas, ou aucun des trois
more-ts-what-grid-start = le début pour { $what }
more-ts-what-grid-end = la fin pour { $what }
more-ts-what-grid-step = le pas pour { $what }
more-ts-grid-open = { $what } : le début et la fin doivent être supérieurs à 0 et inférieurs à 1
more-ts-grid-closed = { $what } : le début et la fin doivent être compris entre 0 et 1
more-ts-grid-order = { $what } : la fin doit être égale ou supérieure au début
more-ts-grid-step = { $what } : le pas doit être supérieur à 0 et au plus égal à la fin moins le début
more-ts-alpha-em = ALPHA doit être supérieur à 0 dans le modèle exponentiel multiplicatif
more-ts-what-start-level = le niveau de départ
more-ts-what-start-trend = la tendance de départ
more-ts-factor-count = indiquez { $period } facteurs saisonniers, un pour chaque observation de la période
more-ts-factors-positive = les facteurs saisonniers multiplicatifs doivent être supérieurs à 0
more-ts-factors-form = les facteurs saisonniers sont des nombres, ou le nom d'une variable
more-ts-not-variable = { $name } n'est pas une variable
more-ts-initial-factors = Facteurs saisonniers initiaux
more-ts-factors-note = Vide : calculés à partir de la série. Sinon un nombre par observation de la période, ou une variable qui les contient, par exemple une variable enregistrée par SEASON
more-ts-smoothing-parameters = Paramètres de lissage
more-ts-parameters-note = Le modèle utilise seulement les paramètres affichés. Une grille aux champs vides prend sa propre plage.
more-ts-start-level = Niveau de départ
more-ts-and-trend = et tendance
more-ts-off-computed = Désactivé : calculés à partir des premières observations
more-ts-apply-smoothing = Appliquer le lissage exponentiel précédent
more-ts-value = Valeur
more-ts-grid-from = Grille de
more-ts-to = à
more-ts-by = par pas de

## ARIMA and autoregression

more-ts-constant-tset = Comme l'indique TSET (inclus au départ)
more-ts-constant-in = Inclus
more-ts-constant-out = Exclu
more-ts-log-none = Aucune
more-ts-log-10 = Log en base 10
more-ts-log-natural = Log naturel
more-ts-forecast-exact = Exact, par le filtre de Kalman
more-ts-forecast-cls = Moindres carrés conditionnels
more-ts-forecast-autoinit = Moindres carrés conditionnels, premières valeurs ajustées d'elles-mêmes
more-ts-apply-no = Non, un nouveau modèle
more-ts-apply-model = Son modèle, estimé de nouveau
more-ts-apply-initial = Ses estimations comme valeurs de départ
more-ts-apply-fit = Ses estimations telles quelles
more-ts-autoregressive = Autorégressif
more-ts-moving-average = Moyenne mobile
more-ts-seasonal-autoregressive = Autorégressif saisonnier
more-ts-seasonal-moving-average = Moyenne mobile saisonnière
more-ts-set-dependent = indiquez la série dépendante
more-ts-set-dependent-regressors = indiquez la série dépendante qui va avec les régresseurs
more-ts-dependent-and-regressor = { $name } est à la fois la série dépendante et un régresseur
more-ts-at-most-1000 = { $what } : la valeur doit être au plus égale à 1000
more-ts-what-ar = l'ordre autorégressif
more-ts-what-ma = l'ordre de la moyenne mobile
more-ts-what-sar = l'ordre autorégressif saisonnier
more-ts-what-sma = l'ordre de la moyenne mobile saisonnière
more-ts-lags-range = les décalages de { $keyword } doivent être des nombres entiers de 1 à 1000
more-ts-what-marquardt = la plus grande constante de Marquardt
more-ts-what-ssq = la variation de la somme des carrés (%)
more-ts-what-pareps = la variation des estimations
more-ts-above-0-at-most = { $what } : la valeur doit être supérieure à 0 et au plus égale à { $most }
more-ts-above-0 = { $what } : la valeur doit être supérieure à 0
more-ts-dependent-series = Série dépendante
more-ts-regressors = Régresseurs
more-ts-nonseasonal = Non saisonnier
more-ts-seasonal = Saisonnier
more-ts-seasonal-period = Période de la partie saisonnière
more-ts-constant = Constante
more-ts-transform-dependent = Transformer la série dépendante
more-ts-lags-to-fit = Décalages à ajuster
more-ts-lags-note = Seulement ces décalages, séparés par des espaces ; vide : tous les décalages jusqu'à l'ordre
more-ts-criteria = Critères
more-ts-marquardt = Plus grande constante de Marquardt
more-ts-stop-ssq = Arrêter quand la somme des carrés varie de moins de (%)
more-ts-stop-estimates = Arrêter quand aucune estimation ne varie de plus de
more-ts-criteria-note = Variation ou niveau vide : le paramètre TSET
more-ts-fitted-forecasts = Valeurs ajustées et prévisions
more-ts-apply-arima = Appliquer l'ARIMA précédent
more-ts-apply-note = Ce que vous définissez ici remplace ses paramètres ; le reste est conservé

## Time ranges

more-ts-forecast-note = Le lissage exponentiel et ARIMA prévoient ces observations. Quand ils enregistrent des variables, des observations au-delà de la fin du fichier sont ajoutées pour contenir les prévisions.
more-ts-use-note = Les procédures de séries temporelles qui suivent n'utilisent que ces observations ; les autres restent dans le fichier, sauf si vous les supprimez.
more-ts-range-by = Indiquer la plage par
more-ts-case-numbers = Numéros d'observation
more-ts-dates = Dates
more-ts-dates-need = Les dates exigent des variables de date : Données > Définir les dates
more-ts-start = Début
more-ts-end = Fin
more-ts-date-needs = Une date exige son champ { $unit } ; les parties suivantes peuvent rester vides
more-ts-start-case = Observation de début
more-ts-end-case = Observation de fin
more-ts-predict-empty = Début vide : juste après la période historique (USE). Fin vide : la dernière observation.
more-ts-use-empty = Début vide : la première observation. Fin vide : la dernière observation. Les deux vides : toutes les observations.
more-ts-delete-outside = Supprimer les observations hors de la plage
more-ts-what-start-unit = le champ { $unit } du début
more-ts-what-end-unit = le champ { $unit } de la fin
more-ts-start-needs = le début exige le champ { $unit }
more-ts-end-needs = la fin exige le champ { $unit }
more-ts-no-dates = les données n'ont aucune variable de date : définissez d'abord les dates
more-ts-end-before-start = la fin précède le début
more-ts-what-first-case = la première observation
more-ts-what-last-case = la dernière observation
more-ts-last-before-first = la dernière observation précède la première
more-ts-first-at-most = la première observation doit être au plus { $cases }

## Sequence charts and case plots

more-ts-case-labels = Libellés des observations
more-ts-case-labels-note = Vide : TSET ID, les variables de date ou les numéros d'observation
more-ts-mark = Marquer où cette variable change
more-ts-format = Format
more-ts-choices-depend = Les choix dépendent du nombre de séries
more-ts-fill-left = Remplir la zone à gauche de la ligne
more-ts-fill-under = Remplir la zone sous la ligne
more-ts-reference-line = Ligne de référence
more-ts-ref-none = Aucune
more-ts-at-mean = À la moyenne
more-ts-at = À
more-ts-several-series = Plusieurs séries
more-ts-join-none = Chaque série séparément
more-ts-join = Relier les valeurs de chaque observation
more-ts-hilo = Seulement la plus haute et la plus basse de chaque observation
more-ts-hilo-count = la plus haute et la plus basse sont affichées pour deux ou trois séries
more-ts-what-reference = la valeur de référence
more-ts-apply-chart = Appliquer le graphique précédent de ce type
