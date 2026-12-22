# The parts every window shares: buttons of the dialogs, file dialogs, the status bar, the log,
# questions before closing, About.

button-ok = OK
button-paste = Einfügen
button-reset = Zurücksetzen
button-cancel = Abbrechen
button-close = Schließen
button-save = Speichern
button-dont-save = Nicht speichern
dialog-syntax = Syntax

filter-data-file = Datendatei
filter-compressed-data-file = Komprimierte Datendatei
filter-excel-workbook = Excel-Arbeitsmappe
filter-web-page = Webseite
filter-pdf-document = PDF-Dokument
filter-png-image = PNG-Bild
filter-svg-image = SVG-Bild

window-data = Daten
window-untitled = Unbenannt
window-active = { $title } (aktiv)
window-drop-files = Daten-, Arbeitsmappen-, Text-, .sps- oder .scout-Dateien hierher ziehen, um sie zu öffnen
window-one-data-one-syntax = Es kann jeweils eine Datendatei und eine Syntaxdatei geöffnet sein
window-opens = Statscraft öffnet .sav-, .zsav-, .xlsx-, .xlsm-, .xls-, .csv-, .txt-, .tab-, .dat-, .sps- und .scout-Dateien
window-not-opened = Nicht geöffnet: { $files } ({ $reasons })

status-ready = Bereit
status-saved-syntax = Syntax gespeichert in { $file }
status-saved-chart = Diagramm gespeichert in { $file }
status-exported = Ausgabe exportiert nach { $file }
status-chart-no-picture = Für diese Diagrammart gibt es kein Bild
status-undone = Rückgängig gemacht: { $syntax }
status-redone = Wiederholt: { $syntax }
status-wait-to-delete-output = Ausgabe kann erst nach Ende des Laufs gelöscht werden
status-wait-for-new-data = Neue Daten können erst nach Ende des Laufs begonnen werden
status-opening = { $file } wird geöffnet
status-running = { $what } wird ausgeführt
status-waiting = { $count } wartend
status-warnings =
    { $count ->
        [one] { $count } Warnung, siehe Protokoll
       *[other] { $count } Warnungen, siehe Protokoll
    }
status-split-layered = Aufgeteilt nach { $variables } (geschichtet)
status-split-separate = Aufgeteilt nach { $variables } (getrennt)
status-filter = Filter: { $name }
status-weight = Gewichtung: { $name }

log-title = Protokoll
log-copy-syntax = Syntax kopieren
log-undone = { $summary }; rückgängig gemacht
log-warning = Warnung: { $warning }

unsaved-quit = Änderungen vor dem Schließen speichern?
unsaved-syntax = Zuerst die Änderungen an der Syntax speichern?
unsaved-output = Zuerst die Ausgabe speichern?
unsaved-data = Zuerst die Änderungen an den Daten speichern?
unsaved-data-item = Daten: { $name }
unsaved-dataset-no-file = { $name }, noch nicht in einer Datei gespeichert
unsaved-no-file = noch nicht in einer Datei gespeichert
unsaved-syntax-item = Syntax: { $name }
unsaved-output-file = Ausgabe: { $name } ({ $file })
unsaved-output-no-file = Ausgabe: { $name }, noch nicht in einer Datei gespeichert

about-title = Über Statscraft
about-version = Version { $version }
about-what = Statistik mit einer Befehlssprache, für .sav-Datendateien.
about-license = Lizenz: MITNC-1.0
about-source = Quellcode
about-themes = Farbschemata
about-fonts = Schriftarten

import-sheet = Tabellenblatt
import-names-first-row = Variablennamen aus der ersten Zeile lesen
import-range = Bereich
import-whole-sheet = ganzes Tabellenblatt
import-delimiter = Trennzeichen
import-comma = Komma
import-semicolon = Semikolon
import-tab = Tabulator
import-names-first-line = Variablennamen aus der ersten Zeile lesen
import-first-line = Erste Zeile

# The update bar under the menu.
update-checking = Es wird nach Updates gesucht
update-up-to-date = Statscraft { $version } ist auf dem neuesten Stand.
update-no-release = Es wurde noch keine Version von Statscraft veröffentlicht.
update-check-failed = Die Suche nach Updates ist fehlgeschlagen: { $error }
update-failed = Das Update ist fehlgeschlagen: { $error }
update-available = Statscraft { $version } ist verfügbar (Sie haben { $current }).
update-release-notes = Versionshinweise
update-unmanaged = Diese Kopie läuft aus { $folder }, was Aktualisieren nicht ersetzen kann: Installieren Sie die neue Version so, wie Sie diese installiert haben, oder verwenden Sie das .deb- oder Tarball-Paket aus den Versionshinweisen.
update-download = Herunterladen
update-mac-replace = Ersetzen Sie dann Statscraft.app durch die App aus dem Download.
update-now = Jetzt aktualisieren
update-windows-restart = Das Fenster wird geschlossen und wieder geöffnet: Speichern Sie zuerst Ihre Arbeit.
update-later = Später
update-downloading = Statscraft { $version } wird heruntergeladen und geprüft
update-installed = Statscraft { $version } ist installiert. Starten Sie das Fenster neu, um es zu verwenden; speichern Sie zuerst Ihre Arbeit.
update-restart-now = Jetzt neu starten
update-saved = Das neue Paket wurde geprüft und als { $file } gespeichert. Installieren Sie es in einem Terminal mit
update-copy-command = Befehl kopieren
update-hint-windows = Lädt das Installationsprogramm herunter und prüft es anhand der Prüfsummen der Version. Danach wird das Fenster geschlossen, das Installationsprogramm aktualisiert Statscraft und öffnet das Fenster wieder.
update-hint-programs = Lädt die neuen Programme herunter, prüft sie anhand der Prüfsummen der Version und ersetzt die Programme in { $folder }.
update-hint-deb = Lädt das Paket in Ihren Ordner Downloads herunter, prüft es anhand der Prüfsummen der Version und installiert es; das System fragt nach Ihrem Passwort.
