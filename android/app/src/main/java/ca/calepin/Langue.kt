package ca.calepin

import android.content.Context
import android.content.res.Resources
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * The UI language, as Jasette's Langue.kt: the texts are written in French
 * in the code, and [t] returns their English translation when the UI is in
 * English. By default ("auto"), the phone's language: French if its locale
 * starts with "fr", otherwise English. The choice is Compose state: changing
 * it redraws everything on screen.
 */
object Langue {
    private const val PREFS = "reglages"
    private const val CLE = "langue"
    private var prefs: android.content.SharedPreferences? = null

    /** "auto", "fr" or "en". */
    var choix by mutableStateOf("auto")
        private set

    fun charger(ctx: Context) {
        val p = ctx.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        prefs = p
        choix = p.getString(CLE, "auto")?.takeIf { it in listOf("auto", "fr", "en") } ?: "auto"
    }

    fun choisir(valeur: String) {
        choix = valeur
        prefs?.edit()?.putString(CLE, valeur)?.apply()
        Widgets.rafraichir()
    }

    /** Is the phone in French? (its locale, not the app's) */
    fun telephoneFrancais(): Boolean {
        val l = Resources.getSystem().configuration.locales
        return l.size() > 0 && l[0].language.startsWith("fr")
    }

    val anglais: Boolean get() = when (choix) {
        "fr" -> false
        "en" -> true
        else -> !telephoneFrancais()
    }
}

/** The text [fr] in the UI language. */
fun t(fr: String): String = if (!Langue.anglais) fr else ANGLAIS[fr] ?: fr

private val ANGLAIS: Map<String, String> = mapOf(
    "Taille du texte" to "Text size",
    "Normale" to "Normal",
    "Dans une note, écarte ou rapproche deux doigts : elle garde sa propre taille." to "In a note, spread or pinch two fingers: it keeps its own size.",
    "Ajouter le total" to "Add the total",
    "Le total est déjà là : il se met à jour tout seul" to "The total is already there: it updates by itself",
    "Aucun montant à additionner" to "No amounts to add up",
    "Rien à mettre en liste" to "Nothing to turn into a list",
    "Faire le total des montants" to "Add up the amounts",
    "En faire une liste de tâches" to "Turn into a task list",
    "Séparer en notes (ou la sélection)" to "Split into notes (or the selection)",
    "Sélectionne une partie de la note, pas toute la note" to "Select part of the note, not all of it",
    "Un seul sujet : sélectionne le passage à séparer" to "One topic only: select the passage to split off",
    "Case à cocher" to "Checkbox",
    "Toucher la tâche pour la cocher" to "Tap the task to check it",
    "Glisser la tâche" to "Slide the task",
    "D'un côté : faite. De l'autre : au bas de sa liste" to "One way: done. The other way: bottom of its list",
    "Fait à droite" to "Done to the right",
    "Au bas à gauche" to "Bottom to the left",
    "Fait à gauche" to "Done to the left",
    "Au bas à droite" to "Bottom to the right",
    "Essaie ici :" to "Try it here:",
    "Au bas" to "Bottom",
    "Note rapide" to "Quick note",
    "Note enregistrée" to "Note saved",
    "Rien à faire. Tes tâches s'affichent ici." to "Nothing to do. Your tasks show here.",
    "Marquer fait" to "Mark done",
    "Adresses enregistrées" to "Addresses saved",
    "À faire" to "To do",
    "Ajouter" to "Add",
    "Ajouter une photo" to "Add a picture",
    "Ajouter un mot…" to "Add a word…",
    "Annuler" to "Cancel",
    "Appareil jumelé : synchro en cours" to "Device paired: syncing",
    "À propos" to "About",
    "Politique de confidentialité" to "Privacy policy",
    "Ouvrir dans le navigateur" to "Open in browser",
    "Arrêter" to "Stop",
    "Aucun compte, aucun serveur : tes notes restent sur tes appareils et se synchronisent directement entre eux, chiffrées de bout en bout. Un code relie tes appareils." to "No account, no server: your notes stay on your devices and sync directly between them, end-to-end encrypted. A code links your devices.",
    "Aucun dossier" to "No folder",
    "Aucun dossier (ex. : Travail/Clients)" to "No folder (e.g. Work/Clients)",
    "Aucune note" to "No notes",
    "Aucune photo. Ajoute-en une dans une note (bouton image en haut)." to "No pictures. Add one in a note (picture button at the top).",
    "Aucune tâche faite pour l'instant" to "No finished tasks yet",
    "Aucun résultat" to "No results",
    "Aujourd'hui" to "Today",
    "Automatique" to "Automatic",
    "Cette semaine" to "This week",
    "Cherche…" to "Searching…",
    "Chercher (mots, note…)" to "Search (words, note…)",
    "Classer" to "File",
    "Code copié" to "Code copied",
    "Tes notes restent chez toi, chiffrées de bout en bout. Sur le serveur Calepin (un ordinateur toujours allumé), clique « Jumeler un appareil », puis écris ici son adresse et le code affiché." to "Your notes stay with you, end-to-end encrypted. On the Calepin server (an always-on computer), click « Pair a device », then type its address and the code shown here.",
    "Jumelé · sur le même Wi-Fi seulement" to "Paired · same Wi-Fi only",
    "Se déjumeler" to "Unpair",
    "Code à 6 chiffres" to "6-digit code",
    "Jumeler" to "Pair",
    "Écris d'abord l'adresse du serveur" to "Type the server's address first",
    "Jumelage…" to "Pairing…",
    "Jumelé : synchro en cours" to "Paired: syncing",
    "Icône de l'app" to "App icon",
    "Sombre" to "Dark",
    "Clair" to "Light",
    "Thème" to "Theme",
    "Blanche" to "White",
    "Le lanceur peut prendre quelques secondes à montrer la nouvelle icône." to "The launcher may take a few seconds to show the new icon.",
    "Par Jonathan Guernon" to "By Jonathan Guernon",
    "Code de tes appareils (à taper sur l'autre) :" to "Your devices' code (type it on the other one):",
    "Code invalide" to "Invalid code",
    "Copier" to "Copy",
    "Modifier les codes" to "Edit codes",
    "Cacher les codes" to "Hide codes",
    "Corbeille" to "Trash",
    "Courriel" to "Email",
    "Créer un code" to "Create a code",
    "Demain" to "Tomorrow",
    "Données" to "Data",
    "Dossier" to "Folder",
    "Dossiers" to "Folders",
    "Échéances" to "Due",
    "Écris… #hashtag pour classer, - pour une liste" to "Write… #hashtag to file, - for a list",
    "Effacer" to "Clear",
    "Enregistrer" to "Save",
    "En retard" to "Overdue",
    "Épingler" to "Pin",
    "Erreur" to "Error",
    "ex. : mon-serveur.tail1234.ts.net" to "e.g. my-server.tail1234.ts.net",
    "Exporter tout…" to "Export everything…",
    "Fait" to "Done",
    "Faites" to "Done",
    "Fermer" to "Close",
    "Hier" to "Yesterday",
    "Image illisible" to "Unreadable image",
    "Importer…" to "Import…",
    "La corbeille est vide." to "The trash is empty.",
    "La langue du téléphone" to "The phone's language",
    "Langue" to "Language",
    "La note va dans la corbeille : on peut la restaurer de là." to "The note goes to the trash: it can be restored from there.",
    "Ligne du temps" to "Timeline",
    "Menu" to "Menu",
    "Mettre à la corbeille ?" to "Move to trash?",
    "Mettre à la corbeille" to "Move to trash",
    "Mot de passe" to "Password",
    "mots" to "words",
    "Non" to "No",
    "Non merci" to "No thanks",
    "Note" to "Note",
    "Note mise à la corbeille" to "Note moved to trash",
    "Note restaurée" to "Note restored",
    "Notes" to "Notes",
    "Nouvelle note" to "New note",
    "Nouvelle tâche…" to "New task…",
    "Oui, le cacher" to "Yes, hide it",
    "…ou rejoindre avec le code d'un autre appareil :" to "…or join with another device's code:",
    "Ouvrir la note" to "Open the note",
    "Photos" to "Photos",
    "Plus tard" to "Later",
    "Rechercher" to "Search",
    "Réglages" to "Settings",
    "Rejoindre" to "Join",
    "Restaurer" to "Restore",
    "Retour" to "Back",
    "Rien à faire. Bravo!" to "Nothing to do. Nice!",
    "Rien d'échu. Les tâches - [ ] avec une date (« demain », « vendredi 17 h », « 15 déc ») apparaissent ici." to "Nothing due. Tasks - [ ] with a date (“tomorrow”, “friday 5pm”, “Dec 15”) show up here.",
    "Rien encore. Écris ta première note!" to "Nothing yet. Write your first note!",
    "Sans date" to "No date",
    "Supprimer" to "Delete",
    "Supprimer pour toujours ?" to "Delete forever?",
    "Supprimer pour toujours" to "Delete forever",
    "Adresse du serveur Calepin (son nom Tailscale). Sur le même Wi-Fi, tes appareils se trouvent aussi tout seuls." to "The Calepin server's address (its Tailscale name). On the same Wi-Fi, your devices also find each other.",
    "Synchro : cherche tes appareils…" to "Sync: looking for your devices…",
    "Synchro entre appareils" to "Sync between devices",
    "Synchro : erreur" to "Sync: error",
    "Synchro lancée" to "Sync started",
    "Synchroniser" to "Sync now",
    "tâches" to "tasks",
    "Tâches" to "Tasks",
    "Synchro" to "Synced",
    "appareil(s)" to "device(s)",
    "Boucles ouvertes" to "Open loops",
    "Boucle fermée" to "Loop closed",
    "Récentes" to "Recent",
    "Réglé" to "Settled",
    "Promis" to "Promised",
    "En attente" to "Waiting",
    "Question" to "Question",
    "Oui, fermer" to "Yes, close it",
    "Aucune boucle ouverte ces 45 derniers jours." to "No open loops in the last 45 days.",
    "Aucune boucle ouverte. Tout est réglé!" to "No open loops. All settled!",
    "Ce que tes notes promettent, attendent ou demandent, pas encore réglé. « Réglé » ajoute ✓ au bout de la ligne." to
        "What your notes promise, wait for or ask, not settled yet. « Settled » adds ✓ at the end of the line.",
    "Titre" to "Title",
    "Toutes" to "All",
    "Toutes les notes" to "All notes",
    "Tout est sur cet appareil. Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons, aussi celle du Calepin de l'ordinateur." to "Everything is on this device. Export a full copy (notes, trash, photos) as a .zip; « Import » reads it back without duplicates, the desktop Calepin's too.",
    "Transformé en tâches" to "Turned into tasks",
    "Transformer" to "Convert",
    "Un .zip exporté par Calepin" to "A .zip exported by Calepin",
    "Utilisateur" to "Username",
    "Vider" to "Empty",
    "Vider la corbeille ?" to "Empty the trash?",
    "Vider la corbeille" to "Empty trash",
)
