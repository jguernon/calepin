import Foundation
import Observation

/// The UI language, as Android's Langue.kt: the texts are written in French
/// in the code, and `t` returns their English translation when the UI is in
/// English. By default ("auto"), the phone's language. Observable: changing
/// it redraws everything on screen.
@Observable
final class Langue {
    static let shared = Langue()
    private static let cle = "langue"

    /// "auto", "fr" or "en".
    private(set) var choix: String

    init() {
        let v = UserDefaults.standard.string(forKey: Langue.cle) ?? "auto"
        choix = ["auto", "fr", "en"].contains(v) ? v : "auto"
    }

    func choisir(_ valeur: String) {
        choix = valeur
        UserDefaults.standard.set(valeur, forKey: Langue.cle)
    }

    /// Is the phone in French? (its preferred language, not the app's)
    static var telephoneFrancais: Bool { (Locale.preferredLanguages.first ?? "").hasPrefix("fr") }

    var anglais: Bool {
        switch choix {
        case "fr": return false
        case "en": return true
        default: return !Langue.telephoneFrancais
        }
    }

    static var anglais: Bool { shared.anglais }
}

/// The text `fr` in the UI language.
func t(_ fr: String) -> String { Langue.anglais ? (anglaisDe[fr] ?? fr) : fr }

/// French or English, picked by the UI language (sentences with numbers).
func fe(_ fr: String, _ en: String) -> String { Langue.anglais ? en : fr }

private let anglaisDe: [String: String] = [
    "Adresses enregistrées": "Addresses saved",
    "À faire": "To do",
    "Ajouter": "Add",
    "Ajouter une photo": "Add a picture",
    "Ajouter un mot…": "Add a word…",
    "Annuler": "Cancel",
    "À propos": "About",
    "Aucun dossier": "No folder",
    "Aucun dossier (ex. : Travail/Clients)": "No folder (e.g. Work/Clients)",
    "Aucune note": "No notes",
    "Aucune photo. Ajoute-en une dans une note (bouton image en haut).": "No pictures. Add one in a note (picture button at the top).",
    "Aucune tâche faite pour l'instant": "No finished tasks yet",
    "Aucun résultat": "No results",
    "Aujourd'hui": "Today",
    "Automatique": "Automatic",
    "Cette semaine": "This week",
    "Cherche…": "Searching…",
    "Chercher (mots, note…)": "Search (words, note…)",
    "Classer": "File",
    "Tes notes restent chez toi, chiffrées de bout en bout. Sur le serveur Calepin (un ordinateur toujours allumé), clique « Jumeler un appareil », puis écris ici son adresse et le code affiché.":
        "Your notes stay with you, end-to-end encrypted. On the Calepin server (an always-on computer), click « Pair a device », then type its address and the code shown here.",
    "Se déjumeler": "Unpair",
    "Code à 6 chiffres": "6-digit code",
    "Jumeler": "Pair",
    "Écris d'abord l'adresse du serveur": "Type the server's address first",
    "Jumelage…": "Pairing…",
    "Jumelé : synchro en cours": "Paired: syncing",
    "Icône de l'app": "App icon",
    "Sombre": "Dark",
    "Clair": "Light",
    "Thème": "Theme",
    "Blanche": "White",
    "Par Jonathan Guernon": "By Jonathan Guernon",
    "Code invalide": "Invalid code",
    "Copier": "Copy",
    "Modifier les codes": "Edit codes",
    "Cacher les codes": "Hide codes",
    "Corbeille": "Trash",
    "Courriel": "Email",
    "Demain": "Tomorrow",
    "Données": "Data",
    "Dossier": "Folder",
    "Dossiers": "Folders",
    "Échéances": "Due",
    "Écris… #hashtag pour classer, - pour une liste": "Write… #hashtag to file, - for a list",
    "Effacer": "Clear",
    "Enregistrer": "Save",
    "En retard": "Overdue",
    "Épingler": "Pin",
    "Erreur": "Error",
    "ex. : mon-serveur.tail1234.ts.net": "e.g. my-server.tail1234.ts.net",
    "Exporter tout…": "Export everything…",
    "Fait": "Done",
    "Faites": "Done",
    "Fermer": "Close",
    "Hier": "Yesterday",
    "Image illisible": "Unreadable image",
    "Importer…": "Import…",
    "La corbeille est vide.": "The trash is empty.",
    "La langue du téléphone": "The phone's language",
    "Langue": "Language",
    "La note va dans la corbeille : on peut la restaurer de là.": "The note goes to the trash: it can be restored from there.",
    "Ligne du temps": "Timeline",
    "Menu": "Menu",
    "Mettre à la corbeille ?": "Move to trash?",
    "Mettre à la corbeille": "Move to trash",
    "Mot de passe": "Password",
    "mots": "words",
    "Non": "No",
    "Non merci": "No thanks",
    "Note": "Note",
    "Note mise à la corbeille": "Note moved to trash",
    "Note restaurée": "Note restored",
    "Notes": "Notes",
    "Nouvelle note": "New note",
    "Nouvelle tâche…": "New task…",
    "Oui, le cacher": "Yes, hide it",
    "Ouvrir la note": "Open the note",
    "Photos": "Photos",
    "Plus tard": "Later",
    "Rechercher": "Search",
    "Réglages": "Settings",
    "Restaurer": "Restore",
    "Retour": "Back",
    "Rien à faire. Bravo!": "Nothing to do. Nice!",
    "Rien d'échu. Les tâches - [ ] avec une date (« demain », « vendredi 17 h », « 15 déc ») apparaissent ici.":
        "Nothing due. Tasks - [ ] with a date (“tomorrow”, “friday 5pm”, “Dec 15”) show up here.",
    "Rien encore. Écris ta première note!": "Nothing yet. Write your first note!",
    "Sans date": "No date",
    "Supprimer": "Delete",
    "Supprimer pour toujours ?": "Delete forever?",
    "Supprimer pour toujours": "Delete forever",
    "Synchro : cherche tes appareils…": "Sync: looking for your devices…",
    "Synchro entre appareils": "Sync between devices",
    "Synchro : erreur": "Sync: error",
    "Synchro lancée": "Sync started",
    "Synchroniser": "Sync now",
    "tâches": "tasks",
    "Tâches": "Tasks",
    "Synchro": "Synced",
    "appareil(s)": "device(s)",
    "Boucles ouvertes": "Open loops",
    "Boucle fermée": "Loop closed",
    "Récentes": "Recent",
    "Réglé": "Settled",
    "Promis": "Promised",
    "En attente": "Waiting",
    "Question": "Question",
    "Oui, fermer": "Yes, close it",
    "Aucune boucle ouverte ces 45 derniers jours.": "No open loops in the last 45 days.",
    "Aucune boucle ouverte. Tout est réglé!": "No open loops. All settled!",
    "Ce que tes notes promettent, attendent ou demandent, pas encore réglé. « Réglé » ajoute ✓ au bout de la ligne.":
        "What your notes promise, wait for or ask, not settled yet. « Settled » adds ✓ at the end of the line.",
    "Titre": "Title",
    "Ajouter le total": "Add the total",
    "Le total est déjà là : il se met à jour tout seul": "The total is already there: it updates by itself",
    "Aucun montant à additionner": "No amounts to add up",
    "Rien à mettre en liste": "Nothing to turn into a list",
    "Faire le total des montants": "Add up the amounts",
    "En faire une liste de tâches": "Turn into a task list",
    "Séparer en notes (ou la sélection)": "Split into notes (or the selection)",
    "Sélectionne une partie de la note, pas toute la note": "Select part of the note, not all of it",
    "Un seul sujet : sélectionne le passage à séparer": "One topic only: select the passage to split off",
    "Taille du texte": "Text size",
    "Texte plus petit": "Smaller text",
    "Texte plus gros": "Larger text",
    "Normale": "Normal",
    "Dans une note, écarte ou rapproche deux doigts : elle garde sa propre taille.": "In a note, spread or pinch two fingers: it keeps its own size.",
    "Case à cocher": "Checkbox",
    "Toucher la tâche pour la cocher": "Tap the task to check it",
    "Glisser la tâche": "Slide the task",
    "D'un côté : faite. De l'autre : au bas de sa liste": "One way: done. The other way: bottom of its list",
    "Fait à droite": "Done to the right",
    "Au bas à gauche": "Bottom to the left",
    "Fait à gauche": "Done to the left",
    "Au bas à droite": "Bottom to the right",
    "Essaie ici :": "Try it here:",
    "Au bas": "Bottom",
    "Note rapide": "Quick note",
    "Note enregistrée": "Note saved",
    "Rien à faire. Tes tâches s'affichent ici.": "Nothing to do. Your tasks show here.",
    "Marquer fait": "Mark done",
    "Ouvre Calepin une première fois.": "Open Calepin once first.",
    "Toutes": "All",
    "Toutes les notes": "All notes",
    "Tout est sur cet appareil. Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons, aussi celle du Calepin de l'ordinateur.":
        "Everything is on this device. Export a full copy (notes, trash, photos) as a .zip; « Import » reads it back without duplicates, the desktop Calepin's too.",
    "Transformé en tâches": "Turned into tasks",
    "Transformer": "Convert",
    "Un .zip exporté par Calepin": "A .zip exported by Calepin",
    "Utilisateur": "Username",
    "Vider": "Empty",
    "Vider la corbeille ?": "Empty the trash?",
    "Vider la corbeille": "Empty trash",
    "Pas encore jumelé à un serveur.": "Not paired with a server yet.",
    "Toucher : copier · garder le doigt : voir": "Tap: copy · hold: show",
    "L'icône change tout de suite; iOS affiche une petite confirmation.": "The icon changes right away; iOS shows a short confirmation.",
    "Une seule note par photo; ajoute des mots pour la retrouver.": "One note per picture; add words to find it again.",
]
