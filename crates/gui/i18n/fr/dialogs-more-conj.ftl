# More dialogs, part conj (filled by key; see dialogs-more.ftl for the shared ones).
# Conjoint, neural networks, correspondence, categorical regression and PCA, multiple correspondence.

## Conjoint: titles and messages

more-conj-title-generate = Générer un plan orthogonal
more-conj-title-display = Afficher un plan orthogonal
more-conj-title-conjoint = Analyse conjointe
more-conj-give-name = { $what } : donnez un nom
more-conj-bad-factor-name = { $name } ne peut pas servir de nom de facteur
more-conj-factor-n = facteur { $n }
more-conj-named-twice = { $name } est utilisé comme nom deux fois
more-conj-levels-count = { $name } nécessite de 2 à 9 niveaux
more-conj-level-number = le niveau { $n } de { $name } nécessite un nombre
more-conj-level-twice = { $name } a le niveau { $value } en double
more-conj-too-many-levels = les facteurs ont plus de 90 niveaux au total
more-conj-what-minimum-cases = le nombre minimal d'observations
more-conj-what-holdout-cases = le nombre d'observations de réserve
more-conj-what-minimum = le minimum
more-conj-what-holdout = l'effectif de réserve
more-conj-more-than-combinations = { $what } : la valeur dépasse les { $full } combinaisons des niveaux
more-conj-what-seed = la graine
more-conj-seed-max = la graine doit valoir 1999999999 au plus
more-conj-choose-plan-out = choisissez le fichier du plan
more-conj-active-not-factors = les variables des données actives ne sont pas ces facteurs : remplacez-les ou enregistrez dans un fichier
more-conj-give-responses = indiquez les variables de réponse
more-conj-not-variable-name = { $name } n'est pas un nom de variable
more-conj-choose-plan-file = choisissez le fichier du plan
more-conj-choose-data-file = choisissez le fichier de données
more-conj-active-both = les données actives ne peuvent pas être à la fois le plan et les réponses : utilisez un fichier pour l'un des deux
more-conj-not-factor-name = { $name } n'est pas un nom de facteur
more-conj-listed-twice = { $name } figure deux fois dans la liste
more-conj-not-in-plan = { $name } n'est pas un facteur du plan
more-conj-ideal-levels = { $name } a { $levels } niveaux ; IDEAL et ANTIIDEAL en demandent au moins trois

## Conjoint: choices

more-conj-replace-active = Remplacer les données actives
more-conj-save-file = Enregistrer dans un fichier de données
more-conj-add-active = Ajouter aux données actives (leurs variables doivent être ces facteurs)
more-conj-format-list = Une liste des profils
more-conj-format-card = Une carte par profil
more-conj-format-both = La liste et les cartes
more-conj-record-score = Un score par profil (plus élevé = meilleur)
more-conj-record-rank = Un rang par profil (1 = le meilleur)
more-conj-record-sequence = Les numéros de profil, du meilleur au moins bon
more-conj-model-discrete = Discret : une utilité par niveau
more-conj-model-linear = Linéaire : l'utilité croît ou décroît avec la valeur
more-conj-model-ideal = Point idéal : le meilleur se situe à une valeur intermédiaire
more-conj-model-antiideal = Point anti-idéal : le pire se situe à une valeur intermédiaire
more-conj-direction-none = Aucune attente
more-conj-direction-more = Plus est mieux
more-conj-direction-less = Moins est mieux
more-conj-print-all = Analyse et simulations
more-conj-print-analysis = Analyse seule
more-conj-print-simulation = Simulations seules
more-conj-print-none = Rien
more-conj-plot-none = Aucun graphique
more-conj-plot-summary = Graphiques du groupe
more-conj-plot-subject = Graphiques de chaque sujet
more-conj-plot-all = Les deux

## Conjoint: dialog

more-conj-active-data = Les données actives
more-conj-a-data-file = Un fichier de données
more-conj-factor-of = Facteur { $n } sur { $count }
more-conj-previous = Précédent
more-conj-next = Suivant
more-conj-new-factor = Nouveau facteur
more-conj-remove-factor = Retirer le facteur
more-conj-name = Nom
more-conj-label = Libellé
more-conj-levels-hint = Niveaux : un nombre et, si vous le souhaitez, un libellé à afficher pour lui
more-conj-value = Valeur
more-conj-remove-level = Retirer le niveau
more-conj-add-level = Ajouter un niveau
more-conj-plan = Plan
more-conj-fewest-profiles = Nombre minimal de profils
more-conj-fewest-hint = Vide, le plan équilibré le plus petit est créé ; davantage de profils sont créés quand le plan le permet
more-conj-holdout-profiles = Profils de réserve
more-conj-mix-holdouts = Mélanger les profils de réserve à ceux du plan
more-conj-random-seed = Graine aléatoire
more-conj-seed-hint = Vide, la graine de la session est utilisée ; la même graine redonne le même plan
more-conj-put-plan = Placer le plan
more-conj-file = Fichier
more-conj-display-hint = Affiche les profils des données actives, d'un plan issu de Générer ou saisi à la main
more-conj-display-factors = Facteurs (vide, tous les facteurs sont affichés)
more-conj-format = Format
more-conj-title-lines = Titre (une ligne chacun)
more-conj-footer-lines = Pied de page (une ligne chacun)
more-conj-card-hint = Sur une carte, )CARD dans une ligne est remplacé par le numéro du profil
more-conj-cards-file = Écrire les cartes dans un fichier texte au lieu de les afficher (facultatif)
more-conj-text-file = Fichier texte
more-conj-responses-in = Les réponses se trouvent dans
more-conj-how-recorded = Mode d'enregistrement des réponses
more-conj-response-variables = Variables de réponse
more-conj-responses-hint = Une par profil évalué du plan, dans l'ordre du plan ; TO est accepté
more-conj-subject = Variable de sujet (facultative)
more-conj-subject-hint = Des observations consécutives de même valeur forment un sujet ; sans elle, toutes les observations forment un seul sujet
more-conj-left-out-discrete = Un facteur omis est analysé comme discret
more-conj-add-plan-factors = Ajouter les facteurs du plan
more-conj-remove = Retirer
more-conj-print = Afficher
more-conj-summary-only = Seulement les tableaux du groupe, pas ceux de chaque sujet
more-conj-utilities = Enregistrer les utilités de chaque sujet dans un fichier de données (facultatif)
more-conj-add-picked = Ajouter la sélection

## Neural networks: choices

more-nn-level-data = Selon les données
more-nn-standardized = Standardisé
more-nn-normalized = Normalisé (0 à 1)
more-nn-adjnormalized = Normalisé ajusté (-1 à 1)
more-nn-none = Aucun
more-nn-default = Par défaut
more-nn-network-info = Informations sur le réseau
more-nn-model-summary = Résumé du modèle
more-nn-classification = Classification
more-nn-parameter-estimates = Estimations des paramètres
more-nn-importance = Importance des variables
more-nn-network-diagram = Diagramme du réseau
more-nn-predicted-by-observed = Prédit selon observé
more-nn-residual-by-predicted = Résidu selon prédit
more-nn-roc = Courbe ROC
more-nn-gain = Gains cumulés
more-nn-lift = Lift
more-nn-tanh = Tangente hyperbolique
more-nn-sigmoid = Sigmoïde
more-nn-default-dependents = Par défaut pour les variables dépendantes
more-nn-identity = Identité
more-nn-softmax = Softmax
more-nn-batch = Par lots
more-nn-online = En ligne
more-nn-minibatch = Par mini-lots
more-nn-default-training = Par défaut pour le type d'apprentissage
more-nn-gradient-descent = Descente de gradient
more-nn-scaled-conjugate = Gradient conjugué à échelle ajustée
more-nn-nrbf = Fonction de base radiale normalisée
more-nn-orbf = Fonction de base radiale ordinaire

## Neural networks: messages

more-nn-bad-name = { $name } ne peut pas servir de nom pour { $what }
more-nn-need-dependent = ajoutez au moins une variable dépendante
more-nn-need-predictor = ajoutez au moins un facteur ou une covariable
more-nn-two-roles = { $name } a deux rôles ; gardez-la dans un seul
more-nn-dependents = Variables dépendantes
more-nn-give = indiquez { $what }
more-nn-what-training = la part d'apprentissage
more-nn-what-testing = la part de test
more-nn-what-holdout = la part de réserve
more-nn-what-predicted = une valeur prédite
more-nn-what-pseudoprob = une pseudo-probabilité
more-nn-what-fewest-units = le nombre minimal d'unités
more-nn-what-most-units = le nombre maximal d'unités
more-nn-units-order = le nombre minimal d'unités doit être inférieur au maximal
more-nn-what-units = le nombre d'unités
more-nn-give-layer-units = indiquez le nombre d'unités de chaque couche
more-nn-online-gradient = l'apprentissage en ligne et par mini-lots utilise la descente de gradient
more-nn-what-batch = la taille des mini-lots
more-nn-what-steps = le nombre d'étapes sans amélioration
more-nn-what-time = la limite de temps
more-nn-what-passes = le nombre maximal de passages
more-nn-units-above = le nombre minimal d'unités dépasse le maximal
more-nn-give-units = indiquez le nombre d'unités
more-nn-what-overlap = le chevauchement
more-nn-overlap-positive = le chevauchement doit être supérieur à 0

## Neural networks: dialog

more-nn-dependents-are = Les variables dépendantes sont
more-nn-rescaling = Remise à l'échelle
more-nn-scale-dependents = Mettre les dépendantes à l'échelle
more-nn-random-training = Au hasard, apprentissage
more-nn-testing = test
more-nn-holdout = réserve
more-nn-by-variable = Selon une variable (au-dessus de 0 : apprentissage, 0 : test, sous 0 : réserve)
more-nn-tables = Tableaux
more-nn-charts = Graphiques
more-nn-predicted = Valeur ou catégorie prédite
more-nn-names = Noms, un par variable dépendante
more-nn-names-hint = Laissés vides, les noms sont ceux propres à la commande
more-nn-pseudoprob = Pseudo-probabilités des dépendantes catégorielles
more-nn-roots = Racines de nom, une par variable dépendante
more-nn-architecture = Architecture
more-nn-units-from = Choisir les unités d'une couche, de
more-two-to = à
more-nn-set-layers = Définir moi-même les couches
more-nn-hidden-layers = Couches cachées
more-nn-auto-units = Laisser la commande choisir les unités
more-nn-units-layer-1 = Unités de la couche 1
more-nn-layer-2 = couche 2
more-nn-hidden-units = Unités cachées
more-nn-output-units = Unités de sortie
more-nn-training = Apprentissage
more-nn-batch-size = Taille des mini-lots
more-nn-batch-hint = Laissée vide, la taille est choisie d'après le nombre d'observations
more-nn-optimization = Optimisation
more-nn-stop-after = Arrêter après
more-nn-steps = étapes sans nouvelle erreur minimale
more-nn-minutes = minutes (vide : pas de limite de temps)
more-nn-passes = passages sur les données (vide : selon le nombre de poids)
more-nn-search-units = Chercher le nombre d'unités, de
more-nn-search-hint = Laissez les deux vides pour que la commande fixe les limites
more-nn-fixed-units = Nombre fixe d'unités
more-nn-overlap = Chevauchement des unités (vide : automatique)

## Correspondence: choices

more-corr-chi-square = Khi-deux
more-corr-euclid-both = Euclidienne, moyennes des lignes et des colonnes retirées
more-corr-euclid-row = Euclidienne, moyennes des lignes retirées
more-corr-euclid-column = Euclidienne, moyennes des colonnes retirées
more-corr-euclid-row-totals = Euclidienne, totaux de lignes égaux, moyennes des lignes retirées
more-corr-euclid-column-totals = Euclidienne, totaux de colonnes égaux, moyennes des colonnes retirées
more-corr-symmetrical = Symétrique
more-corr-principal = Principale
more-corr-row-principal = Principale des lignes
more-corr-column-principal = Principale des colonnes
more-corr-custom = Valeur personnalisée
more-corr-table = Tableau de correspondance
more-corr-row-profiles = Profils des lignes
more-corr-column-profiles = Profils des colonnes
more-corr-row-overview = Aperçu des points lignes
more-corr-column-overview = Aperçu des points colonnes
more-corr-row-confidence = Confiance des points lignes
more-corr-column-confidence = Confiance des points colonnes
more-corr-row-points = Points lignes
more-corr-column-points = Points colonnes
more-corr-row-transformed = Catégories lignes transformées
more-corr-column-transformed = Catégories colonnes transformées

## Correspondence: messages

more-corr-give-smallest = indiquez la plus petite valeur de catégorie de { $name }
more-corr-smallest-whole = la plus petite valeur de catégorie de { $name } doit être un nombre entier
more-corr-give-largest = indiquez la plus grande valeur de catégorie de { $name }
more-corr-largest-whole = la plus grande valeur de catégorie de { $name } doit être un nombre entier
more-corr-smallest-above = la plus petite valeur de catégorie de { $name } dépasse la plus grande
more-corr-too-many = l'étendue de { $name } contient plus de 10000 catégories
more-corr-supplementary-many = { $name } a plus de 200 catégories supplémentaires
more-corr-equal-many = { $name } a plus de 200 catégories dans des groupes égaux
more-corr-group-two = le groupe égal { $group } de { $name } nécessite au moins deux catégories
more-corr-two-active = { $name } nécessite au moins deux catégories actives (un groupe égal compte pour une)
more-corr-choose-row = choisissez la variable des lignes
more-corr-choose-column = choisissez la variable des colonnes
more-corr-string = { $name } est une chaîne ; la commande nécessite des nombres
more-corr-both = { $name } ne peut pas être à la fois la variable des lignes et celle des colonnes
more-corr-dimensions-below = le nombre de dimensions doit être inférieur à 1000000000
more-corr-what-normalization = la valeur de normalisation
more-corr-normalization-range = la valeur de normalisation va de -1 à 1
more-corr-what-permuted = les dimensions des tableaux permutés
more-corr-permuted-below = les dimensions des tableaux permutés doivent être inférieures à 1000000000
more-corr-label-length = la longueur du libellé est un nombre entier de 0 ou plus
more-corr-range-two = représenter une plage de dimensions nécessite au moins deux dimensions
more-corr-what-first = la première dimension représentée
more-corr-first-below = la première dimension représentée doit être inférieure au nombre de dimensions ({ $dims })
more-corr-what-last = la dernière dimension représentée
more-corr-last-range = la dernière dimension représentée doit être supérieure à la première et valoir { $dims } au plus

## Correspondence: dialog

more-corr-row-variable = Variable des lignes
more-corr-column-variable = Variable des colonnes
more-corr-row-categories = Catégories des lignes
more-corr-column-categories = Catégories des colonnes
more-corr-dimensions = Dimensions de la solution
more-corr-distance = Distance
more-corr-normalization = Normalisation
more-corr-custom-hint = Une valeur personnalisée va de -1 (principale des colonnes) à 1 (principale des lignes)
more-corr-permuted = Tableaux permutés, jusqu'à la dimension
more-corr-not-principal = Non tracé avec la normalisation principale
more-corr-longest-label = Libellé le plus long, vide pour les libellés complets
more-corr-only-dimensions = Seulement les dimensions de
more-corr-to = à
more-corr-last-hint = Une dernière dimension vide représente jusqu'à la plus haute
more-corr-range-from = Plage de
more-corr-choose-first = Choisissez d'abord la variable et indiquez son étendue
more-corr-give-range = Indiquez la plus petite et la plus grande valeur de catégorie
more-corr-active = Active
more-corr-supplementary = Supplémentaire
more-corr-equal-group = Groupe égal { $group }

## Categorical PCA: choices

more-catpca-spline-ordinal = Spline ordinale
more-catpca-spline-nominal = Spline nominale
more-catpca-multiple-nominal = Nominale multiple
more-catpca-numeric = Numérique
more-catpca-own-start = Le départ propre à la commande
more-catpca-start-file = Partir d'un fichier
more-catpca-fixed-file = Fixée selon un fichier
more-catpca-rotation-none = Aucune
more-catpca-direct-oblimin = Oblimin direct
more-catpca-corr-quantified = Corrélations des variables quantifiées
more-catpca-descriptives = Descriptives
more-catpca-loadings = Saturations des composantes
more-catpca-corr-original = Corrélations des variables d'origine
more-catpca-quantifications = Quantifications des catégories
more-catpca-vaf = Variance expliquée
more-catpca-object-points = Points objets
more-catpca-category-points = Points catégories
more-catpca-joint-category-points = Points catégories conjoints
more-catpca-transformations = Transformations
more-catpca-residuals = Résidus
more-catpca-biplot = Biplot
more-catpca-triplot = Triplot
more-catpca-projected-centroids = Centroïdes projetés
more-catpca-quantified-variables = Variables quantifiées
more-catpca-approximations = Approximations
more-catpca-recoded-data = Données recodées

## Categorical PCA: messages

more-catpca-what-degree = le degré de la spline de { $name }
more-catpca-degree-range = le degré de la spline de { $name } va de 1 à { $most }
more-catpca-what-knots = les nœuds intérieurs de { $name }
more-catpca-fixed-no-cases = une configuration fixe n'admet pas d'observations supplémentaires
more-catpca-fixed-no-variables = une configuration fixe n'admet pas de variables supplémentaires
more-catpca-choose-configuration = choisissez le fichier de configuration
more-catpca-fixed-scale = une configuration fixe garde sa propre échelle ; laissez la normalisation sur principale des variables
more-catpca-rotation-dimensions = une rotation nécessite au moins deux dimensions
more-catpca-rotation-variables = une rotation nécessite deux variables actives qui ne soient pas nominales multiples
more-catpca-what-kappa = le kappa du promax
more-catpca-kappa-range = le kappa du promax va de 1 à moins de 10000
more-catpca-what-delta = le delta de l'oblimin
more-catpca-delta-range = le delta de l'oblimin vaut 0,8 au plus
more-catpca-choose-projected = choisissez la variable dont les centroïdes sont projetés
more-catpca-projected-onto = les centroïdes projetés nécessitent une variable non nominale multiple sur laquelle projeter

## Categorical PCA: dialog

more-catpca-analysis-variables = Variables d'analyse
more-catpca-scaling-level = Niveau de codage
more-catpca-degree = degré
more-catpca-knots = nœuds
more-catpca-spline-hint = Une spline a un degré à partir de 1 et des nœuds intérieurs à partir de 0
more-catpca-labeling-variables = Variables d'étiquetage (facultatives)
more-catpca-labeling-hint = Non analysées ; elles étiquettent les objets ou sont listées à côté des scores des objets
more-catpca-supplementary-cases = Observations supplémentaires
more-catpca-cases-hint = Numéros d'observation, plages comme 4-9 ; elles sont placées après l'ajustement
more-catpca-configuration-file = Fichier de configuration
more-catpca-configuration-hint = Ses premières variables numériques donnent les scores, une par dimension et par observation
more-catpca-rotation = Rotation
more-catpca-method = Méthode
more-catpca-rotation-hint = Kappa du promax de 1 à moins de 10000 ; delta de l'oblimin 0,8 au plus
more-catpca-kaiser = Normalisation de Kaiser
more-catpca-sort-loadings = Trier les saturations par taille
more-catpca-root-hint = Les variables nominales multiples gardent 3 caractères de la racine des variables quantifiées
more-catpca-write-files = Écrire dans des fichiers
more-catpca-not-independent = Non tracé avec la normalisation indépendante
more-catpca-biplot-centroids = Biplot avec centroïdes au lieu des saturations
more-catpca-project-centroids = Projeter les centroïdes de
more-catpca-choose = choisir
more-catpca-object-labels = Points objets étiquetés par (aucune : numéros d'observation)
more-catpca-loadings-of = Saturations de
more-catpca-onto = Sur les vecteurs de
more-catpca-plot-of = { $plot } de
more-catpca-loading-centroids = Avec les centroïdes des variables nominales multiples
more-catpca-biplot-labels = Objets du biplot étiquetés par (aucune : numéros d'observation)
more-catpca-triplot-labels = Objets du triplot étiquetés par (aucune : numéros d'observation)
more-catpca-none-checked = Sans variable cochée, toutes les variables que le graphique peut montrer sont tracées
more-catpca-dimensions-hint = Seules les variables nominales multiples ont plus d'une dimension à représenter

## Categorical regression

more-catreg-leave-out = Exclure l'observation
more-catreg-fill-mode = Remplacer par le mode
more-catreg-fill-category = Remplacer par une catégorie supplémentaire
more-catreg-numerical-first = Ajuster d'abord chaque variable comme numérique
more-catreg-standardized = À partir des codes standardisés
more-catreg-penalty-none = Aucune
more-catreg-elastic-net = Elastic net
more-catreg-resample-none = Aucun
more-catreg-cross-validation = Validation croisée
more-catreg-model-summary = Résumé du modèle
more-catreg-coefficients = Coefficients
more-catreg-anova = Analyse de variance
more-catreg-corr-quantified = Corrélations des prédicteurs quantifiés
more-catreg-corr-original = Corrélations des prédicteurs d'origine
more-catreg-penalty-table = Tableau des pénalités (avec une pénalité)
more-catreg-predicted = Valeurs prédites
more-catreg-what-start = le début de la pénalité { $penalty }
more-catreg-what-stop = la fin de la pénalité { $penalty }
more-catreg-what-step = le pas de la pénalité { $penalty }
more-catreg-penalty-range = les pénalités { $penalty } exigent 0 <= début <= fin et un pas positif (0 seulement quand la fin égale le début)
more-catreg-penalty-many = les pénalités { $penalty } ont trop de valeurs
more-catreg-set-dependent = définissez la variable dépendante
more-catreg-add-independent = ajoutez au moins une variable indépendante
more-catreg-dependent-twice = { $name } ne peut pas être aussi une variable indépendante
more-catreg-what-convergence = le critère de convergence
more-catreg-convergence-range = le critère de convergence va de 0,000001 à 0,1
more-catreg-what-folds = le nombre de plis
more-catreg-what-samples = le nombre d'échantillons
more-catreg-dependent = Variable dépendante
more-catreg-independents = Variables indépendantes
more-catreg-variable = Variable
more-catreg-recode = Recoder
more-catreg-even-counts = effectifs égaux
more-catreg-width = largeur
more-catreg-codes-hint = Les codes sont des nombres entiers à partir de 1 ; les fractions sont réparties en 7 groupes sauf recodage
more-catreg-stop-fit = Arrêter quand l'ajustement s'améliore de moins de
more-catreg-convergence-hint = De 0,000001 à 0,1
more-catreg-start = Début
more-catreg-penalty = Pénalité
more-catreg-penalties = Pénalités
more-catreg-range-hint = Chaque valeur de début à fin, selon le pas, crée un modèle
more-catreg-prediction-error = Erreur de prédiction
more-catreg-folds = Plis
more-catreg-samples = Échantillons
more-catreg-resample-hint = Vide : 10 plis ou 50 échantillons
more-catreg-needs-penalty = Le tableau des pénalités nécessite une pénalité
more-catreg-quantifications-of = Quantifications de
more-catreg-none-checked = Aucune cochée : toutes les variables
more-catreg-residuals-predictors = Résidus des prédicteurs
more-catreg-coefficients-penalty = Coefficients selon la pénalité
more-catreg-none-checked-list = Aucune cochée dans une liste : toutes les variables
more-catreg-range-from = { $penalty } : de
more-catreg-by = par pas de

## Multiple correspondence

more-mca-discrimination = Mesures de discrimination
more-mca-objects-centroids = Objets et centroïdes
more-mca-biplot-centroids = Centroïdes du biplot de
more-mca-none-checked = Sans variable cochée, toutes les variables d'analyse sont tracées
