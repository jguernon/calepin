package ca.calepin

import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** The screens of the drawer (the desktop's `View`). */
enum class Vue { NOTES, TACHES, BOUCLES, PHOTOS, CORBEILLE, REGLAGES }

/** The note list's filter (the desktop's `Filter`). */
sealed class Filtre {
    data object Archive : Filtre()
    data object Toutes : Filtre()
    data class Tag(val nom: String) : Filtre()
    data class Dossier(val chemin: String) : Filtre()
}

/** The two tabs at the top of the list. */
enum class Onglet { NOTES, ECHEANCES }

enum class FiltreTaches { A_FAIRE, FAITES, TOUTES }

/**
 * The app's state (Compose state, read by every screen) and its actions on
 * the store. Like Jasette's `Depot`: one object, started by MainActivity.
 */
object Depot {
    lateinit var m: Magasin
        private set
    private val principal = Handler(Looper.getMainLooper())

    // ---- data
    var archives by mutableStateOf(listOf<Note>())
        private set
    /** Live notes, pinned first, then most recently modified. */
    var notes by mutableStateOf(listOf<Note>())
        private set
    var corbeille by mutableStateOf(listOf<Note>())
        private set
    /** Live pictures by note id. */
    var images by mutableStateOf(mapOf<String, List<ImageInfo>>())
        private set
    var hashtags by mutableStateOf(listOf<Pair<String, Int>>())
        private set
    /** Every folder with its notes (subfolders included), parents shown too. */
    var dossiers by mutableStateOf(listOf<Pair<String, Int>>())
        private set
    /** Goes up on every reload (and on changes received by sync). */
    var version by mutableIntStateOf(0)
        private set

    // ---- navigation
    var vue by mutableStateOf(Vue.NOTES)
    /** The clock in the notes list: the list shown as the timeline (months, days, the month scrubber). */
    var horloge by mutableStateOf(false)
    var filtre by mutableStateOf<Filtre>(Filtre.Toutes)
    var onglet by mutableStateOf(Onglet.NOTES)
    var filtreTaches by mutableStateOf(FiltreTaches.A_FAIRE)
    var recherche by mutableStateOf("")
    var tiroir by mutableStateOf(false)
    /** The open note (phone layout: shown instead of the list). */
    var ouverte by mutableStateOf<String?>(null)
    /** A new note not written yet: saved on its first letter. */
    var brouillon by mutableStateOf<Note?>(null)
        private set
    /** The bottom bar's short message. */
    var toast by mutableStateOf<String?>(null)
    var toastNo by mutableIntStateOf(0)
        private set

    private var demarre = false
    /** Started: the notes are loaded (the widgets can run without the app). */
    val pret get() = demarre && ::m.isInitialized

    fun demarrer(ctx: Context) {
        if (demarre) return
        demarre = true
        Widgets.initialiser(ctx)
        Langue.charger(ctx)
        ca.calepin.ui.Apparence.charger(ctx)
        ca.calepin.ui.GesteTaches.charger(ctx)
        ca.calepin.ui.TailleTexte.charger(ctx)
        m = Magasin(ctx.applicationContext)
        if (m.meta("bienvenue") == null) {
            if (m.notes().isEmpty()) m.enregistrer(Note.nouvelle("Calepin", if (Langue.anglais) BIENVENUE_EN else BIENVENUE_FR))
            m.ecrireMeta("bienvenue", "1")
        }
        recharger()
        Synchro.demarrer(ctx, m) { principal.post { recharger() } }
    }

    fun recharger() {
        val maintenant = System.currentTimeMillis()
        val (rangees, n) = m.notes().sortedWith(compareByDescending<Note> { it.pinned }.thenByDescending { it.modified }).partition { it.archivee(maintenant) }
        archives = rangees
        notes = n
        corbeille = m.corbeille()
        images = m.toutesImages().groupBy { it.noteId }
        hashtags = m.compteHashtags(n)
        val f = sortedMapOf<String, Int>()
        for (note in n) {
            val parts = note.folder.split('/').filter { it.isNotEmpty() }
            for (k in 1..parts.size) {
                val cle = parts.take(k).joinToString("/")
                f[cle] = (f[cle] ?: 0) + 1
            }
        }
        dossiers = f.entries.map { it.key to it.value }
        version++
        Widgets.rafraichir()
    }

    fun annoncer(msg: String) {
        toast = msg
        toastNo++
    }

    /** A local change: the other devices on the network pull it right away. */
    private fun change() {
        Synchro.change(m)
    }

    fun note(id: String?): Note? = if (id == null) null else notes.firstOrNull { it.id == id } ?: archives.firstOrNull { it.id == id } ?: brouillon?.takeIf { it.id == id }

    /** Opens a note (and the Notes screen). */
    fun ouvrir(id: String) {
        vue = Vue.NOTES
        ouverte = id
    }

    /** A new note, filed in the current folder (or tagged with the current hashtag). */
    fun nouvelle() {
        if (filtre == Filtre.Archive) filtre = Filtre.Toutes
        val dossier = (filtre as? Filtre.Dossier)?.chemin ?: ""
        val corps = (filtre as? Filtre.Tag)?.let { "\n\n#${it.nom}" } ?: ""
        val n = Note.nouvelle("", corps, dossier)
        brouillon = n
        vue = Vue.NOTES
        onglet = Onglet.NOTES
        ouverte = n.id
    }

    /** Saves the open note's title and text (a draft becomes a note on its first letter). */
    fun archiver(id: String, regle: String) {
        val n = m.note(id) ?: brouillon?.takeIf { it.id == id } ?: return
        if (n.deleted) return
        m.enregistrer(n.copy(archive = regle))
        if (brouillon?.id == id) brouillon = null
        recharger()
        change()
    }

    fun enregistrer(id: String, titre: String, corps: String) {
        val n = m.note(id) ?: brouillon?.takeIf { it.id == id } ?: return
        if (n.title == titre && n.body == corps) return
        if (m.note(id) == null && titre.isBlank() && corps == n.body) return
        m.enregistrer(n.copy(title = titre, body = corps))
        if (brouillon?.id == id) brouillon = null
        recharger()
        change()
    }

    /** A note from the quick note card. */
    fun noteRapide(texte: String) {
        m.enregistrer(Note.nouvelle("", texte.trim()))
        recharger()
        change()
        Synchro.maintenant()
    }

    fun basculerTache(noteId: String, ligne: Int) {
        val n = m.note(noteId) ?: return
        m.enregistrer(n.copy(body = Analyse.basculer(n.body, ligne)))
        recharger()
        change()
    }

    /** « Non merci » to a total in a note, on this device only (the desktop's `no_total_key`). */
    fun sansTotal(noteId: String) = m.meta("total_non:$noteId") != null

    fun refuserTotal(noteId: String) {
        m.ecrireMeta("total_non:$noteId", "1")
        version++
    }

    /** Sends a task to the bottom of its list. */
    fun tacheAuBas(noteId: String, ligne: Int) {
        val n = m.note(noteId) ?: return
        val corps = Analyse.tacheAuBas(n.body, ligne)
        if (corps != n.body) remplacerCorps(noteId, corps)
    }

    /** Closes an open loop: « ✓ » at the end of its line. */
    fun fermerBoucle(noteId: String, ligne: Int) {
        val n = m.note(noteId) ?: return
        m.enregistrer(n.copy(body = Analyse.fermerBoucle(n.body, ligne)))
        recharger()
        change()
        annoncer(t("Boucle fermée"))
    }

    fun remplacerCorps(noteId: String, corps: String) {
        val n = m.note(noteId) ?: return
        m.enregistrer(n.copy(body = corps))
        recharger()
        change()
    }

    /**
     * Topics of a note become notes of their own, each filed where notes with
     * the same hashtags live (else in the note's folder), with the note's
     * password answers. Returns their folders. The note's own text is changed
     * by the caller (it is open in the editor).
     */
    fun creerSujets(noteId: String, corps: String, sujets: List<Analyse.Section>): List<String> {
        val n = m.note(noteId) ?: return emptyList()
        val index = notes.filter { it.id != noteId }.map { it.folder to Analyse.hashtags(it.body) }
        return sujets.map { s ->
            val dossier = Analyse.dossierPourTags(index, s.tags) ?: n.folder
            m.enregistrer(
                Note.nouvelle(s.titre, Analyse.texteSection(corps, s.lignes), dossier)
                    .copy(secretsYes = n.secretsYes, secretsNo = n.secretsNo),
            )
            dossier
        }.also {
            recharger()
            change()
        }
    }

    fun epingler(id: String) {
        val n = m.note(id) ?: return
        m.enregistrer(n.copy(pinned = !n.pinned))
        recharger()
        change()
    }

    fun changerDossier(id: String, dossier: String) {
        val n = m.note(id) ?: brouillon?.takeIf { it.id == id } ?: return
        val d = dossier.split('/').map { it.trim() }.filter { it.isNotEmpty() }.joinToString("/")
        if (brouillon?.id == id && m.note(id) == null) {
            brouillon = n.copy(folder = d)
            return
        }
        m.enregistrer(n.copy(folder = d))
        recharger()
        change()
    }

    fun mettreALaCorbeille(id: String) {
        if (brouillon?.id == id) brouillon = null
        if (m.note(id) != null) {
            m.supprimer(id)
            annoncer(t("Note mise à la corbeille"))
        }
        if (ouverte == id) ouverte = null
        recharger()
        change()
    }

    fun restaurer(id: String) {
        m.restaurer(id)
        annoncer(t("Note restaurée"))
        recharger()
        change()
    }

    fun purger(id: String) {
        m.purger(id)
        recharger()
        change()
    }

    fun viderCorbeille() {
        val k = m.viderCorbeille()
        annoncer(if (Langue.anglais) "$k note(s) deleted" else "$k note(s) supprimée(s)")
        recharger()
        change()
    }

    /** The user's answer about a password-looking value (fingerprint kept, never the value). */
    fun repondreSecret(id: String, valeur: String, motDePasse: Boolean) {
        val n = m.note(id) ?: return
        val e = Secrets.empreinte(valeur)
        val oui = n.secretsYes.filter { it != e } + (if (motDePasse) listOf(e) else emptyList())
        val non = n.secretsNo.filter { it != e } + (if (motDePasse) emptyList() else listOf(e))
        m.enregistrer(n.copy(secretsYes = oui, secretsNo = non))
        recharger()
        change()
    }

    /** A task typed in the Tasks screen: added to the « Tâches » note (made if needed). */
    fun ajouterTache(texte: String) {
        val n = m.notes().firstOrNull { it.title == NOTE_TACHES && !it.archivee() } ?: Note.nouvelle(NOTE_TACHES)
        val corps = if (n.body.isNotEmpty() && !n.body.endsWith('\n')) n.body + "\n" else n.body
        m.enregistrer(n.copy(body = corps + "- [ ] $texte"))
        recharger()
        change()
    }

    /** Adds a picture to a note: stored, and referenced by a `![photo](calepin:<id>)` line. */
    fun ajouterImage(noteId: String, octets: ByteArray, titre: String, corps: String): String? {
        // A draft is written first: the picture needs its note.
        val n = m.note(noteId) ?: brouillon?.takeIf { it.id == noteId }?.let { m.enregistrer(it.copy(title = titre, body = corps)).also { brouillon = null } } ?: return null
        val info = m.ajouterImage(n.id, octets) ?: run {
            annoncer(t("Image illisible"))
            return null
        }
        val sep = if (corps.isEmpty() || corps.endsWith('\n')) "" else "\n"
        val nouveau = "$corps$sep![photo](calepin:${info.id})\n"
        m.enregistrer(n.copy(title = titre, body = nouveau))
        recharger()
        change()
        return nouveau
    }

    fun mettreAJourImage(info: ImageInfo) {
        m.poserImage(info.copy(modified = maxOf(System.currentTimeMillis(), info.modified + 1)))
        recharger()
        change()
    }

    // ---- sync settings

    fun creerCode() {
        Synchro.rejoindre(m, Coffre.generer())
        Synchro.maintenant()
        version++
    }

    fun rejoindre(code: String): Boolean = try {
        Synchro.rejoindre(m, Coffre.lire(code))
        Synchro.maintenant()
        change()
        annoncer(t("Appareil jumelé : synchro en cours"))
        version++
        true
    } catch (e: Exception) {
        annoncer(e.message ?: t("Code invalide"))
        false
    }

    /** Pairs with the Calepin server (its address and 6-digit code), as in Jasette. */
    fun jumeler(adresse: String, code: String, fait: () -> Unit) {
        if (adresse.isBlank()) return annoncer(t("Écris d'abord l'adresse du serveur"))
        annoncer(t("Jumelage…"))
        kotlin.concurrent.thread {
            val r = runCatching { Synchro.jumeler(m, adresse.trim(), code) }
            android.os.Handler(android.os.Looper.getMainLooper()).post {
                r.onSuccess {
                    fait()
                    Synchro.maintenant()
                    annoncer(t("Jumelé : synchro en cours"))
                    version++
                }.onFailure { annoncer(it.message ?: t("Erreur")) }
            }
        }
    }

    /** Leaves the server (the notes stay on the phone). */
    fun dejumeler() {
        Synchro.quitter(m)
        Synchro.ecrirePairs(m, emptyList())
        version++
    }

    fun arreterSynchro() {
        Synchro.quitter(m)
        version++
    }

    fun enregistrerPairs(texte: String) {
        Synchro.ecrirePairs(m, texte.split(',', ' ', '\n').map { it.trim() }.filter { it.isNotEmpty() })
        Synchro.maintenant()
        annoncer(t("Adresses enregistrées"))
        version++
    }

    const val NOTE_TACHES = "Tâches"

    private const val BIENVENUE_FR = "Bienvenue dans Calepin! #bienvenue\n\nCe qu'il fait tout seul :\n- écris une liste n'importe comment et il propose d'en faire des tâches\n- un mot de passe dans une note? Il te demande, puis le cache\n- les dates des tâches (« demain 17h », « vendredi ») vont dans Échéances\n\n- [ ] Brancher un autre appareil avec un code (Réglages)\n- [ ] Écrire ma première note demain 9h\n"
    private const val BIENVENUE_EN = "Welcome to Calepin! #welcome\n\nWhat it does on its own:\n- write a list any way you like and it offers to turn it into tasks\n- a password in a note? It asks, then hides it\n- dates in tasks (“tomorrow 5pm”, “friday”) go to Due\n\n- [ ] Connect another device with a code (Settings)\n- [ ] Write my first note tomorrow 9am\n"
}
