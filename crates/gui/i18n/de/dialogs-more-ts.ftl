# More dialogs, part ts (filled by key; see dialogs-more.ftl for the shared ones).

## Window titles

more-ts-title-auto = Autokorrelationen
more-ts-title-cross = Kreuzkorrelationen
more-ts-title-season = Saisonale Zerlegung
more-ts-title-create = Zeitreihen erstellen
more-ts-title-options = Zeitreihenoptionen
more-ts-title-dates = Datum definieren
more-ts-title-smoothing = Exponentielle Glättung
more-ts-title-forecast = Vorhersagezeitraum
more-ts-title-range = Fälle nach Zeitbereich auswählen
more-ts-title-case-plots = Falldiagramme
more-ts-title-sequence = Sequenzdiagramme
more-ts-title-spectra = Spektralanalyse
more-ts-title-areg = Autoregression
more-ts-title-2sls = Zweistufige kleinste Quadrate
more-ts-title-tsmodel = Modelle erstellen
more-ts-title-tsapply = Modelle anwenden

## Autocorrelations and cross-correlations

more-ts-autocorrelations = Autokorrelationen
more-ts-partial = Partielle Autokorrelationen
more-ts-both = Beides
more-ts-series = Reihen
more-ts-paired = Jede Reihe wird mit jeder folgenden gepaart
more-ts-show = Anzeigen
more-ts-most-lags = Höchste Lag-Anzahl
more-ts-empty-tset-7 = Leer: die TSET-Einstellung, anfangs 7
more-ts-empty-tset-16 = Leer: die TSET-Einstellung, anfangs 16
more-ts-se-autocorrelations = Standardfehler der Autokorrelationen
more-ts-independence = Unabhängigkeit (weißes Rauschen)
more-ts-bartlett-ma = Bartlett (gleitender Durchschnitt)
more-ts-transform = Transformieren
more-ts-natural-log-before = Natürlicher Logarithmus (vor der Differenzenbildung)
more-ts-difference-degree = Differenz, Grad
more-ts-seasonal-difference-degree = Saisonale Differenz, Grad
more-ts-period-lower = Periode
more-ts-empty-period-tset = Eine leere Periode übernimmt TSET PERIOD oder die Datumsvariablen
more-ts-what-max-lag = der höchste Lag
more-ts-what-diff = der Grad der Differenzenbildung
more-ts-what-sdiff = der Grad der saisonalen Differenzenbildung
more-ts-what-period = die Periode
more-ts-two-series = Fügen Sie mindestens zwei Reihen hinzu

## Seasonal decomposition

more-ts-additive = Additiv
more-ts-multiplicative = Multiplikativ
more-ts-ma-even = Gleitender Durchschnitt bei gerader Periode
more-ts-ma-plus-one = Über die Periode plus 1, halbes Gewicht an beiden Enden
more-ts-ma-equal = Über die Periode, gleiche Gewichte
more-ts-period = Periode
more-ts-empty-tset-period = Leer: TSET PERIOD oder die Datumsvariablen

## Create time series

more-ts-new-series = Neue Reihen
more-ts-none-yet = noch keine: Reihen wählen, eine Funktion auswählen und hinzufügen
more-ts-names-blanks = Namen werden durch Leerzeichen getrennt: FFT erzeugt zwei, ein Lag-Bereich eine je Ordnung
more-ts-add-picked = Gewählte Reihen hinzufügen
more-ts-pick-pairs = Real- und Imaginärteil paarweise wählen
more-ts-fn-csum = Laufende Summe
more-ts-fn-diff = Differenz
more-ts-fn-sdiff = Saisonale Differenz
more-ts-fn-lag = Lag
more-ts-fn-lead = Lead
more-ts-fn-ma = Zentrierter gleitender Durchschnitt
more-ts-fn-rmed = Gleitender Median
more-ts-fn-pma = Vorausgehender gleitender Durchschnitt
more-ts-fn-t4253h = Glättung (T4253H)
more-ts-fn-fft = Schnelle Fourier-Transformation
more-ts-fn-ifft = Inverse Fourier-Transformation
more-ts-order = Ordnung
more-ts-last-order = Letzte Ordnung
more-ts-span = Spanne
more-ts-min-span = Minimale Spanne
more-ts-what-fn-part = der { $part } von { $function }
more-ts-type-what = { $what } eingeben
more-ts-at-least-order = { $what } muss mindestens der Ordnung entsprechen
more-ts-at-most-span = { $what } darf höchstens der Spanne entsprechen
more-ts-give-names =
    { $function } von { $series } erzeugt { $count } Reihen: Geben Sie { $count } { $count ->
        [one] neuen Namen
       *[other] neue Namen
    } an
more-ts-cannot-name = { $name } kann keine Variable benennen
more-ts-already-variable = { $name } ist bereits eine Variable
more-ts-given-twice = { $name } wurde zweimal angegeben
more-ts-one-new-series = Fügen Sie mindestens eine neue Reihe hinzu

## Time series options

more-ts-newvar-current = Speichern, die der letzten Prozedur ersetzend
more-ts-newvar-none = Nicht speichern
more-ts-newvar-all = Speichern, die früheren behaltend
more-ts-print-default = Standard
more-ts-print-brief = Kurz
more-ts-print-detailed = Ausführlich
more-ts-what-most-new = die höchste Anzahl neuer Variablen
more-ts-what-most-auto = die höchste Anzahl der Autokorrelations-Lags
more-ts-what-most-cross = die höchste Anzahl der Kreuzkorrelations-Lags
more-ts-change-setting = Ändern Sie eine Einstellung oder beginnen Sie mit den Standardwerten
more-ts-only-changed = Nur die geänderten Einstellungen werden geschrieben; die übrigen behalten ihre Sitzungswerte
more-ts-reset-first = Zuerst jede Einstellung auf ihren Anfangswert zurücksetzen
more-ts-new-variables = Neue Variablen
more-ts-most-new-vars = Höchste Anzahl neuer Variablen je Prozedur
more-ts-most-auto-lags = Höchste Anzahl der Autokorrelations-Lags
more-ts-most-cross-lags = Höchste Anzahl der Kreuzkorrelations-Lags
more-ts-confidence = Konfidenzniveau (%)
more-ts-bartlett-se = Bartlett-Standardfehler für Autokorrelationen

## Define dates

more-ts-year = Jahr
more-ts-quarter = Quartal
more-ts-month = Monat
more-ts-week = Woche
more-ts-day = Tag
more-ts-hour = Stunde
more-ts-minute = Minute
more-ts-second = Sekunde
more-ts-cycle = Zyklus
more-ts-observation = Beobachtung
more-ts-unit-obs = Beob.
more-ts-cases-are = Fälle sind
more-ts-cases-years = Jahre
more-ts-cases-years-quarters = Jahre, Quartale
more-ts-cases-years-months = Jahre, Monate
more-ts-cases-years-quarters-months = Jahre, Quartale, Monate
more-ts-cases-days = Tage
more-ts-cases-weeks-days = Wochen, Tage
more-ts-cases-weeks-workdays-5 = Wochen, Arbeitstage (5)
more-ts-cases-weeks-workdays-6 = Wochen, Arbeitstage (6)
more-ts-cases-hours = Stunden
more-ts-cases-days-hours = Tage, Stunden
more-ts-cases-days-workhours = Tage, Arbeitsstunden (8)
more-ts-cases-weeks-days-hours = Wochen, Tage, Stunden
more-ts-cases-weeks-workdays-hours = Wochen, Arbeitstage (5), Stunden (8)
more-ts-cases-minutes = Minuten
more-ts-cases-hours-minutes = Stunden, Minuten
more-ts-cases-days-hours-minutes = Tage, Stunden, Minuten
more-ts-cases-seconds = Sekunden
more-ts-cases-minutes-seconds = Minuten, Sekunden
more-ts-cases-hours-minutes-seconds = Stunden, Minuten, Sekunden
more-ts-cases-cycles = Zyklen einer frei gewählten Periode
more-ts-first-case = Erster Fall
more-ts-obs-per-cycle = Beobachtungen je Zyklus
more-ts-dates-note = Leer: der erste Wert seiner Art. Frühere Datumsvariablen werden ersetzt.
more-ts-what-cycle-period = die Periode des Zyklus
more-ts-type-cycle-period = Geben Sie die Periode des Zyklus ein
more-ts-what-first = der erste { $part }
more-ts-from-to = { $what } muss zwischen { $low } und { $high } liegen

## Exponential smoothing

more-ts-needs-period = ein saisonales Modell braucht eine Periode: Geben Sie sie ein oder definieren Sie zuerst das Datum
more-ts-model-nn = Einfach: kein Trend, keine Saison
more-ts-model-na = Kein Trend, additive Saison
more-ts-model-nm = Kein Trend, multiplikative Saison
more-ts-model-ln = Holt: linearer Trend, keine Saison
more-ts-model-la = Linearer Trend, additive Saison
more-ts-model-lm = Winters: linearer Trend, multiplikative Saison
more-ts-model-en = Exponentieller Trend, keine Saison
more-ts-model-ea = Exponentieller Trend, additive Saison
more-ts-model-em = Exponentieller Trend, multiplikative Saison
more-ts-model-dn = Gedämpfter Trend, keine Saison
more-ts-model-da = Gedämpfter Trend, additive Saison
more-ts-model-dm = Gedämpfter Trend, multiplikative Saison
more-ts-level = Niveau
more-ts-trend = Trend
more-ts-season = Saison
more-ts-trend-damping = Trenddämpfung
more-ts-param-open = { $name } muss über 0 und unter 1 liegen
more-ts-param-closed = { $name } muss zwischen 0 und 1 liegen
more-ts-what-grid = das Raster { $name }
more-ts-grid-all-or-none = Geben Sie Start, Ende und Schrittweite von { $what } an, oder keinen dieser Werte
more-ts-what-grid-start = der Start von { $what }
more-ts-what-grid-end = das Ende von { $what }
more-ts-what-grid-step = die Schrittweite von { $what }
more-ts-grid-open = { $what } muss bei Start und Ende über 0 und unter 1 liegen
more-ts-grid-closed = { $what } muss bei Start und Ende zwischen 0 und 1 liegen
more-ts-grid-order = { $what } muss bei oder über seinem Start enden
more-ts-grid-step = die Schrittweite von { $what } muss über 0 liegen und darf höchstens Ende minus Start sein
more-ts-alpha-em = ALPHA muss im exponentiellen multiplikativen Modell über 0 liegen
more-ts-what-start-level = das Startniveau
more-ts-what-start-trend = der Starttrend
more-ts-factor-count = Geben Sie { $period } saisonale Faktoren an, einen für jeden Fall der Periode
more-ts-factors-positive = multiplikative saisonale Faktoren müssen über 0 liegen
more-ts-factors-form = die saisonalen Faktoren sind Zahlen oder der Name einer Variablen
more-ts-not-variable = { $name } ist keine Variable
more-ts-initial-factors = Anfängliche saisonale Faktoren
more-ts-factors-note = Leer: aus der Reihe berechnet. Sonst eine Zahl je Fall der Periode oder eine Variable, die sie enthält, etwa eine von SEASON gespeicherte
more-ts-smoothing-parameters = Glättungsparameter
more-ts-parameters-note = Das Modell verwendet nur die angezeigten Parameter. Ein Raster mit leeren Feldern nimmt seinen eigenen Bereich.
more-ts-start-level = Startniveau
more-ts-and-trend = und Trend
more-ts-off-computed = Aus: aus den ersten Fällen berechnet
more-ts-apply-smoothing = Die vorherige exponentielle Glättung anwenden
more-ts-value = Wert
more-ts-grid-from = Raster von
more-ts-to = bis
more-ts-by = in Schritten von

## ARIMA and autoregression

more-ts-constant-tset = Wie TSET es vorgibt (anfangs enthalten)
more-ts-constant-in = Enthalten
more-ts-constant-out = Weggelassen
more-ts-log-none = Keine
more-ts-log-10 = Logarithmus zur Basis 10
more-ts-log-natural = Natürlicher Logarithmus
more-ts-forecast-exact = Exakt, mit dem Kalman-Filter
more-ts-forecast-cls = Bedingte kleinste Quadrate
more-ts-forecast-autoinit = Bedingte kleinste Quadrate, erste Werte passen sich selbst an
more-ts-apply-no = Nein, ein neues Modell
more-ts-apply-model = Sein Modell, neu geschätzt
more-ts-apply-initial = Seine Schätzungen als Startwerte
more-ts-apply-fit = Seine Schätzungen unverändert
more-ts-autoregressive = Autoregressiv
more-ts-moving-average = Gleitender Durchschnitt
more-ts-seasonal-autoregressive = Saisonal autoregressiv
more-ts-seasonal-moving-average = Saisonaler gleitender Durchschnitt
more-ts-set-dependent = Legen Sie die abhängige Reihe fest
more-ts-set-dependent-regressors = Legen Sie die abhängige Reihe zu den Regressoren fest
more-ts-dependent-and-regressor = { $name } ist zugleich abhängige Reihe und Regressor
more-ts-at-most-1000 = { $what } darf höchstens 1000 sein
more-ts-what-ar = die autoregressive Ordnung
more-ts-what-ma = die Ordnung des gleitenden Durchschnitts
more-ts-what-sar = die saisonale autoregressive Ordnung
more-ts-what-sma = die saisonale Ordnung des gleitenden Durchschnitts
more-ts-lags-range = die Lags von { $keyword } müssen ganze Zahlen von 1 bis 1000 sein
more-ts-what-marquardt = die größte Marquardt-Konstante
more-ts-what-ssq = die Änderung der Quadratsumme (%)
more-ts-what-pareps = die Änderung der Schätzungen
more-ts-above-0-at-most = { $what } muss über 0 und höchstens { $most } liegen
more-ts-above-0 = { $what } muss über 0 liegen
more-ts-dependent-series = Abhängige Reihe
more-ts-regressors = Regressoren
more-ts-nonseasonal = Nichtsaisonal
more-ts-seasonal = Saisonal
more-ts-seasonal-period = Periode des saisonalen Teils
more-ts-constant = Konstante
more-ts-transform-dependent = Abhängige Reihe transformieren
more-ts-lags-to-fit = Anzupassende Lags
more-ts-lags-note = Nur diese Lags, durch Leerzeichen getrennt; leer: jeder Lag bis zur Ordnung
more-ts-criteria = Kriterien
more-ts-marquardt = Größte Marquardt-Konstante
more-ts-stop-ssq = Beenden, wenn sich die Quadratsumme um weniger ändert als (%)
more-ts-stop-estimates = Beenden, wenn sich keine Schätzung ändert um
more-ts-criteria-note = Leere Änderung oder leeres Niveau: die TSET-Einstellung
more-ts-fitted-forecasts = Angepasste Werte und Vorhersagen
more-ts-apply-arima = Das vorherige ARIMA anwenden
more-ts-apply-note = Was Sie hier festlegen, ersetzt seine Einstellungen; der Rest bleibt erhalten

## Time ranges

more-ts-forecast-note = Exponentielle Glättung und ARIMA sagen diese Fälle vorher. Wenn sie Variablen speichern, werden Fälle hinter dem Dateiende angefügt, die die Vorhersagen aufnehmen.
more-ts-use-note = Die folgenden Zeitreihenprozeduren verwenden nur diese Fälle; die übrigen bleiben in der Datei, sofern Sie sie nicht löschen.
more-ts-range-by = Bereich angeben nach
more-ts-case-numbers = Fallnummern
more-ts-dates = Datumsangaben
more-ts-dates-need = Datumsangaben brauchen Datumsvariablen: Daten > Datum definieren
more-ts-start = Start
more-ts-end = Ende
more-ts-date-needs = Ein Datum braucht seine Einheit { $unit }; die folgenden Teile dürfen leer bleiben
more-ts-start-case = Startfall
more-ts-end-case = Endfall
more-ts-predict-empty = Leerer Start: direkt nach dem historischen Zeitraum (USE). Leeres Ende: der letzte Fall.
more-ts-use-empty = Leerer Start: der erste Fall. Leeres Ende: der letzte Fall. Beide leer: jeder Fall.
more-ts-delete-outside = Fälle außerhalb des Bereichs löschen
more-ts-what-start-unit = die Einheit { $unit } des Starts
more-ts-what-end-unit = die Einheit { $unit } des Endes
more-ts-start-needs = der Start braucht die Einheit { $unit }
more-ts-end-needs = das Ende braucht die Einheit { $unit }
more-ts-no-dates = die Daten haben keine Datumsvariablen: Definieren Sie zuerst das Datum
more-ts-end-before-start = das Ende liegt vor dem Start
more-ts-what-first-case = der erste Fall
more-ts-what-last-case = der letzte Fall
more-ts-last-before-first = der letzte Fall liegt vor dem ersten
more-ts-first-at-most = der erste Fall darf höchstens { $cases } sein

## Sequence charts and case plots

more-ts-case-labels = Fallbeschriftungen
more-ts-case-labels-note = Leer: TSET ID, die Datumsvariablen oder die Fallnummern
more-ts-mark = Markieren, wo sich diese Variable ändert
more-ts-format = Format
more-ts-choices-depend = Die Auswahl hängt von der Anzahl der Reihen ab
more-ts-fill-left = Fläche links der Linie füllen
more-ts-fill-under = Fläche unter der Linie füllen
more-ts-reference-line = Referenzlinie
more-ts-ref-none = Keine
more-ts-at-mean = Beim Mittelwert
more-ts-at = Bei
more-ts-several-series = Mehrere Reihen
more-ts-join-none = Jede Reihe für sich
more-ts-join = Werte jedes Falls verbinden
more-ts-hilo = Nur Höchst- und Tiefstwert jedes Falls
more-ts-hilo-count = Höchst- und Tiefstwert werden bei zwei oder drei Reihen angezeigt
more-ts-what-reference = der Referenzwert
more-ts-apply-chart = Das vorherige Diagramm dieser Art anwenden
