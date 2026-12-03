# French glossary of the window

The terms the French catalogs use, so that every part of the window says the same thing the
same way. Add a term here when a catalog uses it for the first time.

## Conventions

- Standard French, addressing the user as *vous* ("Enregistrez votre travail avant de quitter").
  Buttons, menu items and labels use the infinitive or a noun ("Enregistrer sous...",
  "Ajouter"), not the imperative; sentences to the user may use the imperative of *vous*.
- Capitals as in French: a label starts with a capital and goes on in lower case ("Enregistrer
  les données sous..."); only proper names and acronyms keep capitals inside. A status message
  that is lower case in English stays lower case ("syntaxe enregistrée dans ...").
- Typography: a no-break space (U+00A0) goes before `:`, `;`, `?` and `!` ("Nom :", "Continuer ?").
  Never a narrow no-break space (the window font may lack it). `...` after a menu item that opens
  a dialog is three plain dots, as in English, with no space before. Quotes are the plain `'`
  apostrophe and, where a message quotes a name, the plain `"`; no guillemets.
- Not translated: syntax keywords and command names (FREQUENCIES, CTABLES, SET TVARS), names in
  parentheses after a menu item (CATREG, PROXSCAL, TSMODEL), file extensions, key names in
  shortcuts (Ctrl+C), the product name Statscraft, and names of other programs (Excel, Stata,
  PowerPoint, Word).
- The Delete key is "Suppr", as French keyboards label it.
- Plurals: French uses `one` for 0 and 1. In a Fluent selector write the number as an argument
  in both branches (`[one] { $count } tableau sélectionné`), never the literal 1.
- Decimal comma belongs to the numbers the program formats, not to the catalogs; a number
  written inside a message text uses the comma (0,05).

## Windows and parts of the window

| English | French |
|---|---|
| Data (window, tab) | Données |
| Data View | Vue des données |
| Variable View, Variables (tab) | Vue des variables, Variables |
| Syntax | Syntaxe |
| Output | Résultats |
| Log | Journal |
| Status bar | Barre d'état |
| Settings | Paramètres |
| Dialog | Boîte de dialogue |
| Plugin | Extension |
| AI agents | Agents IA |
| Paper (background of grids and output) | Fond |
| Heading, Title, Notes (output outline) | Intertitre, Titre, Notes |
| Chart | Graphique |
| Table | Tableau |
| Workbook | Classeur |
| Release notes | Notes de version |

## Menus

| English | French |
|---|---|
| File | Fichier |
| Edit | Édition |
| Data | Données |
| Analyze | Analyse |
| Graphs | Graphiques |
| Transform | Transformation |
| Window | Fenêtre |
| Help | Aide |

## Buttons and actions

| English | French |
|---|---|
| OK | OK |
| Paste | Coller |
| Reset | Réinitialiser |
| Cancel | Annuler |
| Close | Fermer |
| Save, Save as... | Enregistrer, Enregistrer sous... |
| Don't save | Ne pas enregistrer |
| Open | Ouvrir |
| Export | Exporter |
| Copy, Copy as text | Copier, Copier comme texte |
| Delete | Supprimer |
| Remove (from a list) | Retirer |
| Undo, Redo | Défaire, Rétablir |
| Find, Replace | Rechercher, Remplacer |
| Run, Run all, Run selection | Exécuter, Tout exécuter, Exécuter la sélection |
| Rename | Renommer |
| Update (a program) | Mettre à jour |

## Data and variables

| English | French |
|---|---|
| Case | Observation |
| Variable | Variable |
| Dataset | Jeu de données |
| Name | Nom |
| Type | Type |
| Format | Format |
| Width | Largeur |
| Decimals | Décimales |
| Label | Libellé |
| Value labels | Libellés des valeurs |
| Missing values | Valeurs manquantes |
| Columns | Colonnes |
| Align | Alignement |
| Measure | Niveau de mesure |
| Role | Rôle |
| String variable | Variable chaîne |
| Filter | Filtre |
| Weight, Weight Cases | Pondération, Pondérer les observations |
| Split File, split by | Scinder le fichier, scindé par |
| Sort ascending, descending | Tri croissant, décroissant |
| Recode | Recoder |
| Compute Variable | Calculer une variable |
| Aggregate | Agréger |
| Merge Files, Add Cases, Add Variables | Fusionner des fichiers, Ajouter des observations, Ajouter des variables |
| Restructure | Restructurer |
| Multiple response set | Ensemble de réponses multiples |
| Time series | Série temporelle |

## Statistics

| English | French |
|---|---|
| Descriptive Statistics | Statistiques descriptives |
| Frequencies | Fréquences |
| Descriptives | Descriptives |
| Explore | Explorer |
| Crosstabs | Tableaux croisés |
| Custom Tables | Tableaux personnalisés |
| Means, Compare Means | Moyennes, Comparer les moyennes |
| Proportions | Proportions |
| One-Sample, Independent-Samples, Paired-Samples T Test | Test t pour un échantillon, pour échantillons indépendants, pour échantillons appariés |
| One-Way ANOVA | ANOVA à un facteur |
| General Linear Model | Modèle linéaire général |
| Generalized Linear Models | Modèles linéaires généralisés |
| Mixed Models | Modèles mixtes |
| Univariate, Multivariate | Univarié, Multivarié |
| Repeated Measures | Mesures répétées |
| Variance Components | Composantes de la variance |
| Correlate, Bivariate, Partial, Distances | Corrélation, Bivariée, Partielle, Distances |
| Regression, Linear, Curve Estimation | Régression, Linéaire, Estimation de courbe |
| Binary, Multinomial Logistic | Logistique binaire, Logistique multinomiale |
| Ordinal, Probit, Quantile | Ordinale, Probit, Quantile |
| Weight Estimation | Estimation pondérée |
| 2-Stage Least Squares, Partial Least Squares | Moindres carrés à deux étapes, Moindres carrés partiels |
| Optimal Scaling | Codage optimal |
| Loglinear, Model Selection | Log-linéaire, Sélection de modèle |
| Classify | Classification |
| K-Means, Hierarchical, TwoStep Cluster | Classification par K-moyennes, hiérarchique, en deux étapes |
| Discriminant | Analyse discriminante |
| Tree | Arbre |
| Nearest Neighbor | Plus proches voisins |
| Naive Bayes | Bayes naïf |
| Neural Networks, Multilayer Perceptron, Radial Basis Function | Réseaux de neurones, Perceptron multicouche, Fonction de base radiale |
| Dimension Reduction, Factor | Réduction de dimension, Analyse factorielle |
| Correspondence Analysis | Analyse des correspondances |
| Principal Components | Composantes principales |
| Scale, Reliability Analysis | Échelle, Analyse de fiabilité |
| Multidimensional Scaling, Unfolding | Positionnement multidimensionnel, Dépliage |
| Weighted Kappa | Kappa pondéré |
| Conjoint | Analyse conjointe |
| Profile, Card, Utility (conjoint) | Profil, Carte, Utilité |
| Holdout, Training, Testing | Réserve, Apprentissage, Test |
| Component loadings | Saturations des composantes |
| Category quantifications | Quantifications des catégories |
| Variance accounted for | Variance expliquée |
| Penalty (regression), Folds | Pénalité, Plis |
| Nonparametric Tests | Tests non paramétriques |
| One Sample, Independent Samples, Related Samples | Un échantillon, Échantillons indépendants, Échantillons liés |
| Chi-square, Runs | Khi-deux, Séquences |
| Survival, Life Tables, Cox Regression | Survie, Tables de mortalité, Régression de Cox |
| Forecasting, Exponential Smoothing | Prévision, Lissage exponentiel |
| Autocorrelations, Cross-Correlations | Autocorrélations, Corrélations croisées |
| Seasonal Decomposition, Spectral Analysis | Décomposition saisonnière, Analyse spectrale |
| Quality Control, Control Charts | Contrôle qualité, Cartes de contrôle |
| Multiple Response | Réponses multiples |
| Missing Value Analysis | Analyse des valeurs manquantes |
| Multiple Imputation, Impute | Imputation multiple, Imputer |
| Complex Samples, Sampling Plan, Analysis Plan | Échantillons complexes, Plan d'échantillonnage, Plan d'analyse |
| Bayesian Statistics | Statistiques bayésiennes |
| Power Analysis | Analyse de puissance |
| Simulation | Simulation |
| Codebook, Case Summaries, OLAP Cubes | Livre de codes, Résumés d'observations, Cubes OLAP |
| Chart Builder, P-P Plots, Q-Q Plots, ROC Curve | Générateur de graphiques, Graphiques P-P, Graphiques Q-Q, Courbe ROC |
| Rank Cases, Optimal Binning, Automatic Recode | Classer les observations, Regroupement optimal, Recodage automatique |
| Pooled (imputation) | Combinés |
| Warning | Avertissement |
| Stress, S-stress (scaling) | stress, S-stress (non traduit) |
| Loadings | Saturations |
| Knots (spline) | Nœuds |
| Untie (ties) | Départager |
| Source (scaling) | Source |
| Standard deviation, Standard error | Écart type, Erreur standard |
| Confidence interval, Confidence level | Intervalle de confiance, Niveau de confiance |
| Pie chart (slices) | Graphique en secteurs (Secteurs) |
| Target (of a process, with specification limits) | Valeur cible |
| Subgroup, Moving range | Sous-groupe, Étendue mobile |
| Nonconforming, Conforming | Non conforme, Conforme |
| Outlier | Valeur aberrante |
| Target (of a model) | Cible |
| Predictor | Prédicteur |
| Peer group | Groupe de pairs |
| Lag, Differencing | Décalage, Différenciation |
| Anomaly index | Indice d'anomalie |
| Seed (random seed) | Graine |
| Intercept, Constant | Constante |
| Within-subjects, Between-subjects | Intra-sujets, Inter-sujets |
| Within-groups, Between-groups | Intra-groupes, Inter-groupes |
| Cut point | Point de coupure |
| Cutoff, Threshold | Seuil |
| Layer (tables, networks, reports) | Couche |
| Stratum, Strata | Strate, Strates |
| Subject (conjoint, repeated measures) | Sujet |
| Odds ratio | Rapport de cotes |
| Prior, Posterior | A priori, A posteriori |
| Listwise, Pairwise | Par liste, Par paires |
| Stepwise, Forward, Backward, Enter | Pas à pas, Ascendant, Descendant, Entrée |
| Leverage | Valeurs de levier |
| Rank, Ties | Rang, Ex aequo |
| Template, Preset, Tag | Modèle, Préréglage, Étiquette |
| User-missing, System-missing | Manquantes utilisateur, Manquantes système |
| Count, Effective count | Effectif, Effectif effectif |
| Lead | Avance |
| Covariate | Covariable |
| Hazard, Cumulative hazard | Risque instantané, Risque cumulé |
| Response rate | Taux de réponse |
| Bootstrap | Bootstrap |
| Goodness of fit | Qualité d'ajustement |
| Eigenvalue | Valeur propre |

## Fragments in sentence templates

The program passes a fragment (a message with `what` in its key) as `{ $what }` into a sentence
template, so a template must work for any fragment, whatever its gender, number or first letter.
One rule for all of them:

- A fragment keeps its article (le, la, l', les, un, une, chaque), in lower case, and never starts
  with a preposition. Every fragment has an article, none is a bare noun.
- A template never puts `{ $what }` after à, de, du, au or any word that contracts or elides with
  the article, and never makes a verb or adjective agree with it. It uses `{ $what } :` (with U+00A0
  before the colon) followed by wording that does not depend on the fragment ("la valeur doit être
  supérieure à 0"), or places the fragment as a direct object after an invariant verb ("indiquez
  { $what }"), or after pour or dans, which never contract.
- A fragment that wraps another fragment uses pour, not de ("le début pour { $what }").

## Prompts under a dialog

The orange line under a dialog tells the user what is missing. One form for all of them: the polite imperative with vous, starting in lower case ("ajoutez au moins une variable", "choisissez la variable dépendante", "indiquez le nom de la variable cible"). 286 of the 297 prompts are already written this way. A prompt that names a list or a field first uses the colon form, with U+00A0 before the colon and the imperative after it (`{ $what } : ajoutez au moins une variable`).
