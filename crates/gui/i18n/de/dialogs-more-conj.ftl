# More dialogs, part conj (filled by key; see dialogs-more.ftl for the shared ones).
# Conjoint, neural networks, correspondence, categorical regression and PCA, multiple correspondence.

## Conjoint: titles and messages

more-conj-title-generate = Orthogonales Design erzeugen
more-conj-title-display = Orthogonales Design anzeigen
more-conj-title-conjoint = Conjoint-Analyse
more-conj-give-name = { $what } braucht einen Namen
more-conj-bad-factor-name = { $name } kann kein Faktorname sein
more-conj-factor-n = Faktor { $n }
more-conj-named-twice = { $name } ist doppelt benannt
more-conj-levels-count = { $name } braucht 2 bis 9 Stufen
more-conj-level-number = Stufe { $n } von { $name } braucht eine Zahl
more-conj-level-twice = { $name } hat die Stufe { $value } doppelt
more-conj-too-many-levels = die Faktoren haben insgesamt mehr als 90 Stufen
more-conj-what-minimum-cases = die Mindestanzahl an Fällen
more-conj-what-holdout-cases = die Anzahl der Holdout-Fälle
more-conj-what-minimum = das Minimum
more-conj-what-holdout = die Holdout-Anzahl
more-conj-more-than-combinations = { $what } ist größer als die { $full } Kombinationen der Stufen
more-conj-what-seed = den Startwert
more-conj-seed-max = der Startwert darf höchstens 1999999999 sein
more-conj-choose-plan-out = wählen Sie die Datei für den Plan
more-conj-active-not-factors = die Variablen der aktiven Daten sind nicht diese Faktoren: ersetzen Sie sie oder speichern Sie in einer Datei
more-conj-give-responses = geben Sie die Antwortvariablen an
more-conj-not-variable-name = { $name } ist kein Variablenname
more-conj-choose-plan-file = wählen Sie die Plandatei
more-conj-choose-data-file = wählen Sie die Datendatei
more-conj-active-both = die aktiven Daten können nicht zugleich Plan und Antworten sein: verwenden Sie für eines eine Datei
more-conj-not-factor-name = { $name } ist kein Faktorname
more-conj-listed-twice = { $name } ist doppelt aufgeführt
more-conj-not-in-plan = { $name } ist kein Faktor des Plans
more-conj-ideal-levels = { $name } hat { $levels } Stufen; IDEAL und ANTIIDEAL brauchen mindestens drei

## Conjoint: choices

more-conj-replace-active = Aktive Daten ersetzen
more-conj-save-file = In einer Datendatei speichern
more-conj-add-active = Zu den aktiven Daten hinzufügen (ihre Variablen müssen diese Faktoren sein)
more-conj-format-list = Eine Liste der Profile
more-conj-format-card = Eine Karte je Profil
more-conj-format-both = Die Liste und die Karten
more-conj-record-score = Eine Bewertung je Profil (höher ist besser)
more-conj-record-rank = Ein Rang je Profil (1 ist am besten)
more-conj-record-sequence = Die Profilnummern, vom besten bis zum schlechtesten
more-conj-model-discrete = Diskret: ein Nutzen je Stufe
more-conj-model-linear = Linear: der Nutzen steigt oder fällt mit dem Wert
more-conj-model-ideal = Idealpunkt: am besten bei einem Wert dazwischen
more-conj-model-antiideal = Anti-Idealpunkt: am schlechtesten bei einem Wert dazwischen
more-conj-direction-none = Keine Erwartung
more-conj-direction-more = Mehr ist besser
more-conj-direction-less = Weniger ist besser
more-conj-print-all = Analyse und Simulationen
more-conj-print-analysis = Nur Analyse
more-conj-print-simulation = Nur Simulationen
more-conj-print-none = Nichts
more-conj-plot-none = Keine Diagramme
more-conj-plot-summary = Diagramme der Gruppe
more-conj-plot-subject = Diagramme je Proband
more-conj-plot-all = Beide

## Conjoint: dialog

more-conj-active-data = Die aktiven Daten
more-conj-a-data-file = Eine Datendatei
more-conj-factor-of = Faktor { $n } von { $count }
more-conj-previous = Zurück
more-conj-next = Weiter
more-conj-new-factor = Neuer Faktor
more-conj-remove-factor = Faktor entfernen
more-conj-name = Name
more-conj-label = Beschriftung
more-conj-levels-hint = Stufen: eine Zahl und, wenn Sie möchten, eine Beschriftung zur Anzeige
more-conj-value = Wert
more-conj-remove-level = Stufe entfernen
more-conj-add-level = Stufe hinzufügen
more-conj-plan = Plan
more-conj-fewest-profiles = Mindestzahl Profile
more-conj-fewest-hint = Leer erzeugt den kleinsten ausgewogenen Plan; mehr Profile entstehen, wenn der Plan sie aufnehmen kann
more-conj-holdout-profiles = Holdout-Profile
more-conj-mix-holdouts = Holdouts unter die Profile des Plans mischen
more-conj-random-seed = Zufallsstartwert
more-conj-seed-hint = Leer verwendet den Startwert der Sitzung; derselbe Startwert erzeugt wieder denselben Plan
more-conj-put-plan = Plan ablegen
more-conj-file = Datei
more-conj-display-hint = Zeigt die Profile der aktiven Daten, eines mit Erzeugen angelegten Plans oder eines von Hand eingegebenen
more-conj-display-factors = Faktoren (leer zeigt alle Faktoren)
more-conj-format = Format
more-conj-title-lines = Titel (je eine Zeile)
more-conj-footer-lines = Fußzeile (je eine Zeile)
more-conj-card-hint = Auf einer Karte wird )CARD in einer Zeile durch die Profilnummer ersetzt
more-conj-cards-file = Karten in eine Textdatei schreiben statt sie anzuzeigen (optional)
more-conj-text-file = Textdatei
more-conj-responses-in = Die Antworten stehen in
more-conj-how-recorded = Wie die Antworten erfasst sind
more-conj-response-variables = Antwortvariablen
more-conj-responses-hint = Eine je bewertetem Profil des Plans, in der Reihenfolge des Plans; TO ist erlaubt
more-conj-subject = Probandenvariable (optional)
more-conj-subject-hint = Aufeinanderfolgende Fälle mit einem Wert bilden einen Probanden; ohne sie bilden alle Fälle einen
more-conj-left-out-discrete = Ein weggelassener Faktor wird als diskret analysiert
more-conj-add-plan-factors = Faktoren des Plans hinzufügen
more-conj-remove = Entfernen
more-conj-print = Ausgabe
more-conj-summary-only = Nur die Tabellen der Gruppe, nicht die der einzelnen Probanden
more-conj-utilities = Nutzen je Proband in einer Datendatei speichern (optional)
more-conj-add-picked = Ausgewählte hinzufügen

## Neural networks: choices

more-nn-level-data = Aus den Daten
more-nn-standardized = Standardisiert
more-nn-normalized = Normalisiert (0 bis 1)
more-nn-adjnormalized = Angepasst normalisiert (-1 bis 1)
more-nn-none = Keine
more-nn-default = Standard
more-nn-network-info = Netzinformationen
more-nn-model-summary = Modellzusammenfassung
more-nn-classification = Klassifikation
more-nn-parameter-estimates = Parameterschätzungen
more-nn-importance = Wichtigkeit der Variablen
more-nn-network-diagram = Netzdiagramm
more-nn-predicted-by-observed = Vorhergesagt nach beobachtet
more-nn-residual-by-predicted = Residuum nach vorhergesagt
more-nn-roc = ROC-Kurve
more-nn-gain = Kumulative Gewinne
more-nn-lift = Lift
more-nn-tanh = Tangens hyperbolicus
more-nn-sigmoid = Sigmoid
more-nn-default-dependents = Standard für die abhängigen Variablen
more-nn-identity = Identität
more-nn-softmax = Softmax
more-nn-batch = Batch
more-nn-online = Online
more-nn-minibatch = Mini-Batch
more-nn-default-training = Standard für die Trainingsart
more-nn-gradient-descent = Gradientenabstieg
more-nn-scaled-conjugate = Skaliertes konjugiertes Gradientenverfahren
more-nn-nrbf = Normalisierte radiale Basisfunktion
more-nn-orbf = Gewöhnliche radiale Basisfunktion

## Neural networks: messages

more-nn-bad-name = { $name } ist kein zulässiger Name für { $what }
more-nn-need-dependent = fügen Sie mindestens eine abhängige Variable hinzu
more-nn-need-predictor = fügen Sie mindestens einen Faktor oder eine Kovariate hinzu
more-nn-two-roles = { $name } hat zwei Rollen; behalten Sie sie nur in einer
more-nn-dependents = Abhängige Variablen
more-nn-give = geben Sie { $what } an
more-nn-what-training = den Trainingsanteil
more-nn-what-testing = den Testanteil
more-nn-what-holdout = den Holdout-Anteil
more-nn-what-predicted = einen vorhergesagten Wert
more-nn-what-pseudoprob = eine Pseudowahrscheinlichkeit
more-nn-what-fewest-units = die kleinste Einheitenzahl
more-nn-what-most-units = die größte Einheitenzahl
more-nn-units-order = die kleinste Einheitenzahl muss unter der größten liegen
more-nn-what-units = die Anzahl der Einheiten
more-nn-give-layer-units = geben Sie die Anzahl der Einheiten jeder Schicht an
more-nn-online-gradient = Online- und Mini-Batch-Training verwenden den Gradientenabstieg
more-nn-what-batch = die Mini-Batch-Größe
more-nn-what-steps = die Schritte ohne Verbesserung
more-nn-what-time = das Zeitlimit
more-nn-what-passes = die höchste Anzahl an Durchläufen
more-nn-units-above = die kleinste Einheitenzahl liegt über der größten
more-nn-give-units = geben Sie die Anzahl der Einheiten an
more-nn-what-overlap = die Überlappung
more-nn-overlap-positive = die Überlappung muss über 0 liegen

## Neural networks: dialog

more-nn-dependents-are = Abhängige Variablen sind
more-nn-rescaling = Neuskalierung
more-nn-scale-dependents = Abhängige Variablen skalieren
more-nn-random-training = Zufällig, Training
more-nn-testing = Test
more-nn-holdout = Holdout
more-nn-by-variable = Nach einer Variablen (über 0 Training, 0 Test, unter 0 Holdout)
more-nn-tables = Tabellen
more-nn-charts = Diagramme
more-nn-predicted = Vorhergesagter Wert oder vorhergesagte Kategorie
more-nn-names = Namen, einer je abhängiger Variable
more-nn-names-hint = Bleibt das Feld leer, gelten die eigenen Namen des Befehls
more-nn-pseudoprob = Pseudowahrscheinlichkeiten kategorialer abhängiger Variablen
more-nn-roots = Namensstämme, einer je abhängiger Variable
more-nn-architecture = Architektur
more-nn-units-from = Einheiten einer Schicht wählen, von
more-two-to = bis
more-nn-set-layers = Schichten selbst festlegen
more-nn-hidden-layers = Verborgene Schichten
more-nn-auto-units = Einheiten vom Befehl wählen lassen
more-nn-units-layer-1 = Einheiten in Schicht 1
more-nn-layer-2 = Schicht 2
more-nn-hidden-units = Verborgene Einheiten
more-nn-output-units = Ausgabeeinheiten
more-nn-training = Training
more-nn-batch-size = Mini-Batch-Größe
more-nn-batch-hint = Bleibt das Feld leer, wird die Größe nach der Anzahl der Fälle gewählt
more-nn-optimization = Optimierung
more-nn-stop-after = Anhalten nach
more-nn-steps = Schritten ohne neuen niedrigsten Fehler
more-nn-minutes = Minuten (leer: kein Zeitlimit)
more-nn-passes = Durchläufen durch die Daten (leer: nach der Anzahl der Gewichte)
more-nn-search-units = Anzahl der Einheiten suchen, von
more-nn-search-hint = Lassen Sie beide leer, damit der Befehl die Grenzen setzt
more-nn-fixed-units = Feste Anzahl von Einheiten
more-nn-overlap = Überlappung der Einheiten (leer: automatisch)

## Correspondence: choices

more-corr-chi-square = Chi-Quadrat
more-corr-euclid-both = Euklidisch, Zeilen- und Spaltenmittelwerte entfernt
more-corr-euclid-row = Euklidisch, Zeilenmittelwerte entfernt
more-corr-euclid-column = Euklidisch, Spaltenmittelwerte entfernt
more-corr-euclid-row-totals = Euklidisch, gleiche Zeilensummen, Zeilenmittelwerte entfernt
more-corr-euclid-column-totals = Euklidisch, gleiche Spaltensummen, Spaltenmittelwerte entfernt
more-corr-symmetrical = Symmetrisch
more-corr-principal = Prinzipal
more-corr-row-principal = Zeilen-Prinzipal
more-corr-column-principal = Spalten-Prinzipal
more-corr-custom = Benutzerdefinierter Wert
more-corr-table = Korrespondenztabelle
more-corr-row-profiles = Zeilenprofile
more-corr-column-profiles = Spaltenprofile
more-corr-row-overview = Übersicht der Zeilenpunkte
more-corr-column-overview = Übersicht der Spaltenpunkte
more-corr-row-confidence = Konfidenz der Zeilenpunkte
more-corr-column-confidence = Konfidenz der Spaltenpunkte
more-corr-row-points = Zeilenpunkte
more-corr-column-points = Spaltenpunkte
more-corr-row-transformed = Transformierte Zeilenkategorien
more-corr-column-transformed = Transformierte Spaltenkategorien

## Correspondence: messages

more-corr-give-smallest = geben Sie den kleinsten Kategorienwert von { $name } an
more-corr-smallest-whole = der kleinste Kategorienwert von { $name } muss eine ganze Zahl sein
more-corr-give-largest = geben Sie den größten Kategorienwert von { $name } an
more-corr-largest-whole = der größte Kategorienwert von { $name } muss eine ganze Zahl sein
more-corr-smallest-above = der kleinste Kategorienwert von { $name } liegt über dem größten
more-corr-too-many = der Bereich von { $name } enthält mehr als 10000 Kategorien
more-corr-supplementary-many = { $name } hat mehr als 200 supplementäre Kategorien
more-corr-equal-many = { $name } hat mehr als 200 Kategorien in Gleichheitsgruppen
more-corr-group-two = Gleichheitsgruppe { $group } von { $name } braucht mindestens zwei Kategorien
more-corr-two-active = { $name } braucht mindestens zwei aktive Kategorien (eine Gleichheitsgruppe zählt als eine)
more-corr-choose-row = wählen Sie die Zeilenvariable
more-corr-choose-column = wählen Sie die Spaltenvariable
more-corr-string = { $name } ist eine Stringvariable; der Befehl braucht Zahlen
more-corr-both = { $name } kann nicht zugleich Zeilen- und Spaltenvariable sein
more-corr-dimensions-below = die Anzahl der Dimensionen muss unter 1000000000 liegen
more-corr-what-normalization = den Normalisierungswert
more-corr-normalization-range = der Normalisierungswert liegt zwischen -1 und 1
more-corr-what-permuted = die Dimensionen der permutierten Tabellen
more-corr-permuted-below = die Dimensionen der permutierten Tabellen müssen unter 1000000000 liegen
more-corr-label-length = die Beschriftungslänge ist eine ganze Zahl ab 0
more-corr-range-two = für einen Bereich von Dimensionen im Diagramm sind mindestens zwei nötig
more-corr-what-first = die erste dargestellte Dimension
more-corr-first-below = die erste dargestellte Dimension muss unter der Anzahl der Dimensionen ({ $dims }) liegen
more-corr-what-last = die letzte dargestellte Dimension
more-corr-last-range = die letzte dargestellte Dimension muss über der ersten und höchstens bei { $dims } liegen

## Correspondence: dialog

more-corr-row-variable = Zeilenvariable
more-corr-column-variable = Spaltenvariable
more-corr-row-categories = Zeilenkategorien
more-corr-column-categories = Spaltenkategorien
more-corr-dimensions = Dimensionen der Lösung
more-corr-distance = Distanz
more-corr-normalization = Normalisierung
more-corr-custom-hint = Ein benutzerdefinierter Wert reicht von -1 (Spalten-Prinzipal) bis 1 (Zeilen-Prinzipal)
more-corr-permuted = Permutierte Tabellen, bis Dimension
more-corr-not-principal = Wird bei Prinzipal-Normalisierung nicht gezeichnet
more-corr-longest-label = Längste Beschriftung, leer für vollständige Beschriftungen
more-corr-only-dimensions = Nur Dimensionen von
more-corr-to = bis
more-corr-last-hint = Eine leere letzte Dimension zeichnet bis zur höchsten
more-corr-range-from = Bereich von
more-corr-choose-first = Wählen Sie zuerst die Variable und geben Sie ihren Bereich an
more-corr-give-range = Geben Sie den kleinsten und den größten Kategorienwert an
more-corr-active = Aktiv
more-corr-supplementary = Supplementär
more-corr-equal-group = Gleichheitsgruppe { $group }

## Categorical PCA: choices

more-catpca-spline-ordinal = Spline ordinal
more-catpca-spline-nominal = Spline nominal
more-catpca-multiple-nominal = Mehrfach nominal
more-catpca-numeric = Numerisch
more-catpca-own-start = Der eigene Start des Befehls
more-catpca-start-file = Aus einer Datei starten
more-catpca-fixed-file = Fest nach einer Datei
more-catpca-rotation-none = Keine
more-catpca-direct-oblimin = Direktes Oblimin
more-catpca-corr-quantified = Korrelationen der quantifizierten Variablen
more-catpca-descriptives = Deskriptive Statistiken
more-catpca-loadings = Komponentenladungen
more-catpca-corr-original = Korrelationen der ursprünglichen Variablen
more-catpca-quantifications = Kategorienquantifizierungen
more-catpca-vaf = Erklärte Varianz
more-catpca-object-points = Objektpunkte
more-catpca-category-points = Kategorienpunkte
more-catpca-joint-category-points = Gemeinsame Kategorienpunkte
more-catpca-transformations = Transformationen
more-catpca-residuals = Residuen
more-catpca-biplot = Biplot
more-catpca-triplot = Triplot
more-catpca-projected-centroids = Projizierte Zentroide
more-catpca-quantified-variables = Quantifizierte Variablen
more-catpca-approximations = Approximationen
more-catpca-recoded-data = Umkodierte Daten

## Categorical PCA: messages

more-catpca-what-degree = den Spline-Grad von { $name }
more-catpca-degree-range = der Spline-Grad von { $name } reicht von 1 bis { $most }
more-catpca-what-knots = die inneren Knoten von { $name }
more-catpca-fixed-no-cases = eine feste Konfiguration lässt keine supplementären Fälle zu
more-catpca-fixed-no-variables = eine feste Konfiguration lässt keine supplementären Variablen zu
more-catpca-choose-configuration = wählen Sie die Konfigurationsdatei
more-catpca-fixed-scale = eine feste Konfiguration behält ihre eigene Skala; lassen Sie die Normalisierung bei Variablen-Prinzipal
more-catpca-rotation-dimensions = eine Rotation braucht mindestens zwei Dimensionen
more-catpca-rotation-variables = eine Rotation braucht zwei aktive Variablen, die nicht mehrfach nominal sind
more-catpca-what-kappa = das Kappa von Promax
more-catpca-kappa-range = das Kappa von Promax liegt von 1 bis unter 10000
more-catpca-what-delta = das Delta von Oblimin
more-catpca-delta-range = das Delta von Oblimin beträgt höchstens 0.8
more-catpca-choose-projected = wählen Sie die Variable, deren Zentroide projiziert werden
more-catpca-projected-onto = projizierte Zentroide brauchen eine Variable, die nicht mehrfach nominal ist, als Ziel der Projektion

## Categorical PCA: dialog

more-catpca-analysis-variables = Analysevariablen
more-catpca-scaling-level = Skalierungsniveau
more-catpca-degree = Grad
more-catpca-knots = Knoten
more-catpca-spline-hint = Ein Spline hat einen Grad ab 1 und innere Knoten ab 0
more-catpca-labeling-variables = Beschriftungsvariablen (optional)
more-catpca-labeling-hint = Nicht analysiert; sie beschriften Objekte oder werden neben den Objektwerten aufgelistet
more-catpca-supplementary-cases = Supplementäre Fälle
more-catpca-cases-hint = Fallnummern, Bereiche wie 4-9; sie werden nach der Anpassung platziert
more-catpca-configuration-file = Konfigurationsdatei
more-catpca-configuration-hint = Ihre ersten numerischen Variablen liefern die Werte, eine je Dimension, für jeden Fall
more-catpca-rotation = Rotation
more-catpca-method = Methode
more-catpca-rotation-hint = Kappa von Promax von 1 bis unter 10000; Delta von Oblimin höchstens 0.8
more-catpca-kaiser = Kaiser-Normalisierung
more-catpca-sort-loadings = Ladungen nach Größe sortieren
more-catpca-root-hint = Mehrfach nominale Variablen behalten 3 Zeichen des Stamms der quantifizierten Variablen
more-catpca-write-files = In Dateien schreiben
more-catpca-not-independent = Wird bei unabhängiger Normalisierung nicht gezeichnet
more-catpca-biplot-centroids = Biplot mit Zentroiden statt Ladungen
more-catpca-project-centroids = Zentroide projizieren von
more-catpca-choose = wählen
more-catpca-object-labels = Objektpunkte beschriftet nach (keine: Fallnummern)
more-catpca-loadings-of = Ladungen von
more-catpca-onto = Auf die Vektoren von
more-catpca-plot-of = { $plot } von
more-catpca-loading-centroids = Mit Zentroiden mehrfach nominaler Variablen
more-catpca-biplot-labels = Biplot-Objekte beschriftet nach (keine: Fallnummern)
more-catpca-triplot-labels = Triplot-Objekte beschriftet nach (keine: Fallnummern)
more-catpca-none-checked = Ist keine Variable markiert, werden alle Variablen gezeichnet, die das Diagramm zeigen kann
more-catpca-dimensions-hint = Nur mehrfach nominale Variablen haben mehr als eine Dimension zum Zeichnen

## Categorical regression

more-catreg-leave-out = Fall ausschließen
more-catreg-fill-mode = Modus einsetzen
more-catreg-fill-category = Zusätzliche Kategorie einsetzen
more-catreg-numerical-first = Zuerst jede Variable numerisch anpassen
more-catreg-standardized = Aus den standardisierten Kodes
more-catreg-penalty-none = Keiner
more-catreg-elastic-net = Elastic Net
more-catreg-resample-none = Keines
more-catreg-cross-validation = Kreuzvalidierung
more-catreg-model-summary = Modellzusammenfassung
more-catreg-coefficients = Koeffizienten
more-catreg-anova = Varianzanalyse
more-catreg-corr-quantified = Korrelationen der quantifizierten Prädiktoren
more-catreg-corr-original = Korrelationen der ursprünglichen Prädiktoren
more-catreg-penalty-table = Tabelle der Strafterme (mit einem Strafterm)
more-catreg-predicted = Vorhergesagte Werte
more-catreg-what-start = den Start des Strafterms { $penalty }
more-catreg-what-stop = das Ende des Strafterms { $penalty }
more-catreg-what-step = die Schrittweite des Strafterms { $penalty }
more-catreg-penalty-range = die Strafterme { $penalty } brauchen 0 <= Start <= Ende und eine positive Schrittweite (0 nur, wenn das Ende gleich dem Start ist)
more-catreg-penalty-many = die Strafterme { $penalty } haben zu viele Werte
more-catreg-set-dependent = legen Sie die abhängige Variable fest
more-catreg-add-independent = fügen Sie mindestens eine unabhängige Variable hinzu
more-catreg-dependent-twice = { $name } kann nicht zugleich eine unabhängige Variable sein
more-catreg-what-convergence = das Konvergenzkriterium
more-catreg-convergence-range = das Konvergenzkriterium liegt von 0.000001 bis 0.1
more-catreg-what-folds = die Anzahl der Teilmengen (Folds)
more-catreg-what-samples = die Anzahl der Stichproben
more-catreg-dependent = Abhängige Variable
more-catreg-independents = Unabhängige Variablen
more-catreg-variable = Variable
more-catreg-recode = Umkodieren
more-catreg-even-counts = gleiche Häufigkeiten
more-catreg-width = Breite
more-catreg-codes-hint = Kodes sind ganze Zahlen ab 1; Dezimalzahlen werden in 7 Gruppen geteilt, sofern nicht umkodiert
more-catreg-stop-fit = Anhalten, wenn sich die Anpassung um weniger verbessert als
more-catreg-convergence-hint = Von 0.000001 bis 0.1
more-catreg-start = Start
more-catreg-penalty = Strafterm
more-catreg-penalties = Strafterme
more-catreg-range-hint = Jeder Wert von Start bis Ende in der Schrittweite erzeugt ein Modell
more-catreg-prediction-error = Vorhersagefehler
more-catreg-folds = Teilmengen (Folds)
more-catreg-samples = Stichproben
more-catreg-resample-hint = Leer: 10 Teilmengen oder 50 Stichproben
more-catreg-needs-penalty = Die Tabelle der Strafterme braucht einen Strafterm
more-catreg-quantifications-of = Quantifizierungen von
more-catreg-none-checked = Keine markiert: alle Variablen
more-catreg-residuals-predictors = Residuen der Prädiktoren
more-catreg-coefficients-penalty = Koeffizienten gegen den Strafterm
more-catreg-none-checked-list = Keine in einer Liste markiert: alle Variablen
more-catreg-range-from = { $penalty }: von
more-catreg-by = Schritt

## Multiple correspondence

more-mca-discrimination = Diskriminationsmaße
more-mca-objects-centroids = Objekte und Zentroide
more-mca-biplot-centroids = Biplot-Zentroide von
more-mca-none-checked = Ist keine Variable markiert, werden alle Analysevariablen gezeichnet
