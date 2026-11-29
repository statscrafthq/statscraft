# The parts every window shares: buttons of the dialogs, file dialogs, the status bar, the log,
# questions before closing, About.

button-ok = OK
button-paste = Coller
button-reset = Réinitialiser
button-cancel = Annuler
button-close = Fermer
button-save = Enregistrer
button-dont-save = Ne pas enregistrer
dialog-syntax = Syntaxe

filter-data-file = Fichier de données
filter-compressed-data-file = Fichier de données compressé
filter-excel-workbook = Classeur Excel
filter-web-page = Page web
filter-pdf-document = Document PDF
filter-png-image = Image PNG
filter-svg-image = Image SVG

window-data = Données
window-untitled = Sans titre
window-active = { $title } (actif)
window-drop-files = Déposez des fichiers de données, classeurs, textes, .sps ou .scout pour les ouvrir
window-one-data-one-syntax = un seul fichier de données et un seul fichier de syntaxe ouverts à la fois
window-opens = Statscraft ouvre les fichiers .sav, .zsav, .xlsx, .xlsm, .xls, .csv, .txt, .tab, .dat, .sps et .scout
window-not-opened = non ouvert : { $files } ({ $reasons })

status-ready = Prêt
status-saved-syntax = syntaxe enregistrée dans { $file }
status-saved-chart = graphique enregistré dans { $file }
status-exported = résultats exportés dans { $file }
status-chart-no-picture = ce type de graphique n'a pas encore d'image
status-undone = annulé : { $syntax }
status-redone = rétabli : { $syntax }
status-wait-to-delete-output = attendez la fin de l'exécution pour supprimer les résultats
status-wait-for-new-data = attendez la fin de l'exécution pour créer de nouvelles données
status-opening = Ouverture de { $file }
status-running = Exécution de { $what }
status-waiting = { $count } en attente
status-warnings =
    { $count ->
        [one] { $count } avertissement, voir le journal
       *[other] { $count } avertissements, voir le journal
    }
status-split-layered = Scindé par { $variables } (superposé)
status-split-separate = Scindé par { $variables } (séparé)
status-filter = Filtre : { $name }
status-weight = Pondération : { $name }

log-title = Journal
log-copy-syntax = Copier la syntaxe
log-undone = { $summary } ; annulé
log-warning = avertissement : { $warning }

unsaved-quit = Enregistrer les modifications avant de fermer ?
unsaved-syntax = Enregistrer d'abord les modifications de la syntaxe ?
unsaved-output = Enregistrer d'abord les résultats ?
unsaved-data = Enregistrer d'abord les modifications des données ?
unsaved-data-item = Données : { $name }
unsaved-dataset-no-file = { $name }, pas encore enregistré dans un fichier
unsaved-no-file = pas encore enregistré dans un fichier
unsaved-syntax-item = Syntaxe : { $name }
unsaved-output-file = Résultats : { $name } ({ $file })
unsaved-output-no-file = Résultats : { $name }, pas encore enregistrés dans un fichier

about-title = À propos de Statscraft
about-version = Version { $version }
about-what = Statistiques avec un langage de commandes, sur des fichiers de données .sav.
about-license = Licence : MIT
about-source = Code source
about-themes = Thèmes de couleurs
about-fonts = Polices

import-sheet = Feuille
import-names-first-row = Lire les noms des variables dans la première ligne
import-range = Plage
import-whole-sheet = feuille entière
import-delimiter = Séparateur
import-comma = Virgule
import-semicolon = Point-virgule
import-tab = Tabulation
import-names-first-line = Lire les noms des variables dans la première ligne
import-first-line = Première ligne

# The update bar under the menu.
update-checking = Recherche de mises à jour
update-up-to-date = Statscraft { $version } est à jour.
update-no-release = Aucune version de Statscraft n'a encore été publiée.
update-check-failed = La recherche de mises à jour a échoué : { $error }
update-failed = La mise à jour a échoué : { $error }
update-available = Statscraft { $version } est disponible (vous avez { $current }).
update-release-notes = Notes de version
update-unmanaged = Cette copie s'exécute depuis { $folder }, que la mise à jour ne peut pas remplacer : installez la nouvelle version comme vous avez installé celle-ci, ou utilisez le .deb ou l'archive des notes de version.
update-download = Télécharger
update-mac-replace = Remplacez ensuite Statscraft.app par celui du téléchargement.
update-now = Mettre à jour maintenant
update-windows-restart = La fenêtre se ferme puis se rouvre : enregistrez d'abord votre travail.
update-later = Plus tard
update-downloading = Téléchargement et vérification de Statscraft { $version }
update-installed = Statscraft { $version } est installé. Redémarrez la fenêtre pour l'utiliser ; enregistrez d'abord votre travail.
update-restart-now = Redémarrer maintenant
update-saved = Le nouveau paquet est vérifié et enregistré sous { $file }. Installez-le dans un terminal avec
update-copy-command = Copier la commande
update-hint-windows = Télécharge le programme d'installation et le vérifie avec les sommes de contrôle de la version. La fenêtre se ferme alors, le programme d'installation met à jour Statscraft et rouvre la fenêtre.
update-hint-programs = Télécharge les nouveaux programmes, les vérifie avec les sommes de contrôle de la version et remplace ceux de { $folder }.
update-hint-deb = Télécharge le paquet dans votre dossier Téléchargements, le vérifie avec les sommes de contrôle de la version et l'installe ; le système demande votre mot de passe.
