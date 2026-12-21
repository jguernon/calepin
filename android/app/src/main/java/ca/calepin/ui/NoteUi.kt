package ca.calepin.ui

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.PersistableBundle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.ui.graphics.vector.ImageVector
import ca.calepin.archivee
import ca.calepin.echeanceArchive
import ca.calepin.suggererArchive
import ca.calepin.Analyse
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Secrets
import ca.calepin.Totaux
import ca.calepin.t
import kotlinx.coroutines.delay
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/** The open note's text being edited (saved 500 ms after the last keystroke, as the desktop). */
class Edition(n: Note) {
    val id = n.id
    /** The text's size in this note (two fingers change it). */
    var taille by mutableStateOf(TailleTexte.de(n.id))
    var titre by mutableStateOf(n.title)
    var corps by mutableStateOf(TextFieldValue(n.body))
    var sale by mutableStateOf(false)
    /** Phone layout: the note's tasks instead of its text. */
    var vueTaches by mutableStateOf(false)
    /** Topics set aside with « Plus tard » (the desktop's split_key): they come back once the topics change. */
    var pucesEcartees by mutableStateOf(setOf<Int>())

    @Composable
    fun totalPropose(): Int? = remember(corps.text, Depot.version) {
        Totaux.proposer(corps.text)?.takeIf { !Depot.sansTotal(id) }
    }

    @Composable
    fun pucesProposees(): IntRange? = remember(corps.text, pucesEcartees) {
        Analyse.suitesDePuces(corps.text).firstOrNull { s ->
            s.first !in pucesEcartees && s.none { Totaux.compte(corps.text, it) }
        }
    }

    @Composable
    fun archiveProposee(note: Note): Boolean = note.archive.isEmpty() && !note.pinned &&
        remember(titre, corps.text) { suggererArchive(titre, corps.text) }

    var sujetsEcartes by mutableStateOf(setOf<String>())
    /** The split banner waits a little after opening (the cut lines show right away). */
    var banniereSujets by mutableStateOf(false)
    /** « Modifier les codes »: the passwords shown and editable (no pills, no copy) until hidden again or another note. */
    var revelerCodes by mutableStateOf(false)

    fun cleSujets(s: List<Analyse.Section>) = s.joinToString("\u001f") { it.titre }

    /** The topics to show (cut lines, banner), or null. */
    fun sujets(): List<Analyse.Section>? = Analyse.suggestionSeparer(corps.text)?.takeIf { cleSujets(it) !in sujetsEcartes }

    /** Every topic but the first becomes a note; the first stays here. */
    fun separerTout(s: List<Analyse.Section>) {
        enregistrer()
        val texte = corps.text
        val n = Depot.creerSujets(id, texte, s.drop(1)).size
        remplacer(Analyse.texteSection(texte, s[0].lignes))
        Depot.annoncer(if (Langue.anglais) "$n new note(s) created and filed" else "$n nouvelle(s) note(s) créée(s) et classée(s)")
    }

    /** The scissors of one cut line: that topic alone becomes a note. */
    fun couper(sec: Analyse.Section) {
        enregistrer()
        val texte = corps.text
        val dossier = Depot.creerSujets(id, texte, listOf(sec)).firstOrNull().orEmpty()
        remplacer(Analyse.sansSection(texte, sec.lignes))
        val ou = if (dossier.isEmpty()) "" else " ($dossier)"
        Depot.annoncer(if (Langue.anglais) "“${sec.titre}” is now a note of its own$ou" else "« ${sec.titre} » est maintenant une note$ou")
    }
    /** A new note: the text takes the keyboard. */
    val nouvelle = n.title.isEmpty() && Depot.m.note(n.id) == null

    fun enregistrer() {
        if (!sale) return
        sale = false
        Depot.enregistrer(id, titre, corps.text)
    }

    /** The text before its totals were last updated: going back to it stands. */
    private var avantTotaux: String? = null
    /** Goes up when the text must take the keyboard (a total was just added). */
    var prendreClavier by mutableStateOf(0)

    /** Brings the totals up to date once typing pauses: the cursor stays where it was. */
    fun rafraichirTotaux() {
        val avant = corps.text
        if (avant == avantTotaux) return
        val apres = Totaux.rafraichir(avant, Langue.anglais) ?: return
        val debut = avant.commonPrefixWith(apres).length
        val queue = avant.drop(debut).commonSuffixWith(apres.drop(debut)).length
        fun place(c: Int) = if (c <= debut) c else if (c >= avant.length - queue) apres.length - (avant.length - c) else debut
        avantTotaux = avant
        corps = TextFieldValue(apres, TextRange(place(corps.selection.start), place(corps.selection.end)))
        sale = true
        enregistrer()
    }

    /** « Ajouter le total »: under the amounts, the cursor on the empty line between them. */
    fun ajouterTotal(liste: Int) {
        val (texte, ligne) = Totaux.ajouter(corps.text, liste, Langue.anglais) ?: return
        val place = texte.split('\n').take(ligne).sumOf { it.length + 1 }
        corps = TextFieldValue(texte, TextRange(place))
        sale = true
        enregistrer()
        prendreClavier++
    }

    /** The Σ button: a total under the amounts, even after a « Non merci ». */
    fun boutonTotal() {
        val texte = corps.text
        val liste = Totaux.aAdditionner(texte, texte.take(corps.selection.min).count { it == '\n' })
        if (liste != null) {
            vueTaches = false
            ajouterTotal(liste)
        } else {
            val deja = texte.split('\n').any(Totaux::estTotal)
            Depot.annoncer(t(if (deja) "Le total est déjà là : il se met à jour tout seul" else "Aucun montant à additionner"))
        }
    }

    /** The list button: the selection, the bullets or the paragraph become tasks. */
    fun boutonListe() {
        val texte = corps.text
        val sel = corps.selection
        // A selection that stops at the start of a line doesn't take that line.
        val fin = if (!sel.collapsed && texte[sel.max - 1] == '\n') sel.max - 1 else sel.max
        val premiere = texte.take(sel.min).count { it == '\n' }
        val (nouveau, ligne) = Analyse.mettreEnTaches(texte, premiere, maxOf(premiere, texte.take(fin).count { it == '\n' }), !sel.collapsed)
            ?: return Depot.annoncer(t("Rien à mettre en liste"))
        if (ligne == null) {
            remplacer(nouveau)
            Depot.annoncer(t("Transformé en tâches"))
            return
        }
        vueTaches = false
        corps = TextFieldValue(nouveau, TextRange(nouveau.split('\n').take(ligne + 1).sumOf { it.length + 1 } - 1))
        sale = true
        enregistrer()
        prendreClavier++
    }

    /** The scissors button: the selection becomes a note of its own; without one, the note is split by topic, even after a « Plus tard ». */
    fun boutonCiseaux() {
        val texte = corps.text
        val sel = corps.selection
        if (!sel.collapsed) {
            // A selection that stops at the start of a line doesn't take that line.
            val fin = if (texte[sel.max - 1] == '\n') sel.max - 1 else sel.max
            val premiere = texte.take(sel.min).count { it == '\n' }
            val sec = Analyse.decouper(texte, premiere, maxOf(premiere, texte.take(fin).count { it == '\n' }))
                ?: return Depot.annoncer(t("Sélectionne une partie de la note, pas toute la note"))
            couper(sec)
            return
        }
        val sujets = Analyse.suggestionSeparer(texte)
            ?: return Depot.annoncer(t("Un seul sujet : sélectionne le passage à séparer"))
        separerTout(sujets)
    }

    /** Replaces the whole text (task toggles, conversions) and saves right away. */
    fun remplacer(texte: String) {
        corps = TextFieldValue(texte, TextRange(corps.selection.start.coerceAtMost(texte.length)))
        sale = true
        enregistrer()
    }
}

// ------------------------------------------------------------ the note's bar

@Composable
fun BarreNote(note: Note, edition: Edition) {
    val ctx = LocalContext.current
    var confirmer by remember { mutableStateOf(false) }
    var dossier by remember { mutableStateOf(false) }
    val photo = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val octets = runCatching { ctx.contentResolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull() ?: return@rememberLauncherForActivityResult
        edition.enregistrer()
        val nouveau = Depot.ajouterImage(edition.id, octets, edition.titre, edition.corps.text)
        if (nouveau != null) {
            edition.corps = TextFieldValue(nouveau, TextRange(nouveau.length))
            edition.sale = false
        }
    }
    BarreHaut(
        navigationIcon = {
            IconeBouton(Icones.retour, t("Retour"), P.iconeBarre, taille = 26.dp) {
                edition.enregistrer()
                Depot.ouverte = null
            }
        },
        title = {
            Column(Modifier.clip(forme(8.dp)).clickable { dossier = true }.padding(vertical = 2.dp, horizontal = 4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icones.dossier, null, tint = P.textePale, modifier = Modifier.size(14.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        note.folder.ifEmpty { t("Aucun dossier") }, color = P.texte, fontSize = 14.sp, maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Text(
                    (if (Langue.anglais) "edited " else "modifiée ") + dateLongue(note.modified),
                    color = P.textePale, fontSize = 12.sp, maxLines = 1,
                )
            }
        },
        actions = {
            val cache = remember(note.body, note.secretsYes) {
                Secrets.detecter(note.body).any { it.genre == Secrets.Genre.MOT_DE_PASSE && Secrets.empreinte(it.valeur) in note.secretsYes }
            }
            if (cache) {
                IconeBouton(
                    if (edition.revelerCodes) Icones.oeilBarre else Icones.oeil,
                    t(if (edition.revelerCodes) "Cacher les codes" else "Modifier les codes"),
                    if (edition.revelerCodes) P.averti else P.iconeBarre, taille = 20.dp,
                ) { edition.revelerCodes = !edition.revelerCodes }
            }
            MenusNote(note, edition, ajouterPhoto = {
                photo.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            }) { confirmer = true }
        },
    )
    if (confirmer) {
        Confirmation(
            titre = t("Mettre à la corbeille ?"),
            texte = t("La note va dans la corbeille : on peut la restaurer de là."),
            action = t("Corbeille"),
            fermer = { confirmer = false },
        ) {
            edition.enregistrer()
            Depot.mettreALaCorbeille(note.id)
        }
    }
    if (dossier) DialogueDossier(note) { dossier = false }
}

/** Files the note in a folder ("Travail/Clients"): typed, or picked among the existing ones. */
@Composable
private fun DialogueDossier(note: Note, fermer: () -> Unit) {
    var texte by remember { mutableStateOf(note.folder) }
    AlertDialog(
        onDismissRequest = fermer,
        containerColor = P.menu,
        title = { Text(t("Dossier"), color = P.texteFort) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                ChampTexte(texte, t("Aucun dossier (ex. : Travail/Clients)")) { texte = it }
                Column(Modifier.heightIn(max = 220.dp).verticalScroll(rememberScrollState())) {
                    for ((f, _) in Depot.dossiers) {
                        Row(
                            Modifier.fillMaxWidth().clip(forme(8.dp)).clickable { texte = f }.padding(horizontal = 8.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(Icones.dossier, null, tint = P.icone, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(10.dp))
                            Text(f, color = if (f == texte) P.texteFort else P.texte, fontSize = 15.sp)
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                fermer()
                Depot.changerDossier(note.id, texte)
            }) { Text(t("Classer"), color = P.accent) }
        },
        dismissButton = { TextButton(onClick = fermer) { Text(t("Annuler")) } },
    )
}

// ------------------------------------------------------------ the note's page

@Composable
fun EcranNote(note: Note, edition: Edition) {
    // Autosave, 500 ms after the last change.
    LaunchedEffect(edition, edition.titre, edition.corps.text) {
        if (edition.sale) {
            delay(500)
            edition.enregistrer()
            edition.rafraichirTotaux()
        }
    }
    DisposableEffect(edition) { onDispose { edition.enregistrer() } }
    // An outside change (sync) follows, unless the note is being edited.
    LaunchedEffect(note.body, note.title) {
        if (!edition.sale) {
            if (note.body != edition.corps.text) {
                edition.corps = TextFieldValue(note.body, TextRange(edition.corps.selection.start.coerceAtMost(note.body.length)))
            }
            if (note.title != edition.titre) edition.titre = note.title
        }
    }
    val texte = edition.corps.text
    val taches = remember(texte) { Analyse.taches(texte) }
    val enTaches = edition.vueTaches && taches.isNotEmpty()
    val defile = rememberScrollState()
    val marge = 18.dp
    val auDepart = remember(edition) { intArrayOf(edition.taille) }
    Column(
        Modifier.fillMaxSize().background(P.fil)
            .pincement(
                edition, debut = { auDepart[0] = edition.taille },
                zoom = { z ->
                    if (!edition.vueTaches) {
                        val n = (auDepart[0] * z).roundToInt().coerceIn(TailleTexte.MIN, TailleTexte.MAX)
                        if (n != edition.taille) {
                            edition.taille = n
                            Depot.annoncer("${t("Taille du texte")} : $n")
                        }
                    }
                },
                fin = { TailleTexte.garder(edition.id, edition.taille) },
            )
            .ombreHaut(defile).verticalScroll(defile)
            .padding(start = marge, end = marge, top = marge),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row {
            Box(Modifier.weight(1f)) {
                if (edition.titre.isEmpty()) {
                    Text(
                        note.titreAffiche.ifEmpty { t("Titre") }, color = P.textePale.copy(alpha = 0.6f), fontSize = 26.sp,
                        fontWeight = FontWeight.Bold, lineHeight = 34.sp, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                }
                BasicTextField(
                    edition.titre,
                    {
                        edition.titre = it.replace("\n", " ")
                        edition.sale = true
                    },
                    textStyle = TextStyle(color = P.texteFort, fontSize = 26.sp, fontWeight = FontWeight.Bold, lineHeight = 34.sp),
                    cursorBrush = SolidColor(P.accent),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        if (Partages.partagee(note.id)) {
            Row(
                Modifier.clip(forme(8.dp)).background(P.accent.copy(alpha = 0.12f))
                    .clickable { edition.enregistrer(); Partages.consulter(note.id) }
                    .padding(horizontal = 10.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(Icones.partager, null, tint = P.accent, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(7.dp))
                Text(partageTexte("Partagée par moi", "Shared by me"), color = P.texteFort, fontSize = 13.sp)
            }
        }
        Bannieres(note, edition)
        if (taches.isNotEmpty()) {
            val faites = taches.count { it.faite }
            Segments {
                Segment(Icones.carnet, t("Note"), !enTaches) { edition.vueTaches = false }
                Segment(Icones.taches, (if (Langue.anglais) "Tasks " else "Tâches ") + "$faites/${taches.size}", enTaches) {
                    edition.enregistrer()
                    edition.vueTaches = true
                }
            }
        }
        if (enTaches) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                for (tache in taches) {
                    key(tache.texte, tache.ligne) {
                        RangeeTache(tache, auBas = { edition.remplacer(Analyse.tacheAuBas(edition.corps.text, tache.ligne)) }) {
                            edition.remplacer(Analyse.basculer(edition.corps.text, tache.ligne))
                        }
                    }
                }
            }
        } else {
            Editeur(note, edition)
            val images = Depot.images[note.id].orEmpty()
            if (images.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    for (i in images) Vignette(i, Modifier.fillMaxWidth().heightIn(max = 420.dp).clip(forme(10.dp)), ajuster = true)
                }
            }
        }
        Spacer(Modifier.height(160.dp))
    }
}

/** A task row (the desktop's `task_row`): checkbox (or a row that slides), text that wraps under its first line, due chip. */
@Composable
fun RangeeTache(tache: Analyse.Tache, auBas: () -> Unit, onClick: () -> Unit) = ALaTailleDeDepart { TacheGlissante(tache.faite, onClick, auBas) {
    ContenuTache(tache, !GesteTaches.glisser, onClick)
} }

@Composable
internal fun ContenuTache(tache: Analyse.Tache, actif: Boolean, onClick: () -> Unit) {
    val due = remember(tache.texte, tache.faite) { if (tache.faite) null else ca.calepin.Echeances.dansTexte(tache.texte, java.time.LocalDate.now()) }
    Row(
        Modifier.fillMaxWidth().clip(forme(8.dp)).clickable(enabled = actif, onClick = onClick).padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.Top,
    ) {
        MarqueTache(tache.faite, Modifier.padding(top = 1.dp))
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                tache.texte, color = if (tache.faite) P.textePale else P.texteFort, fontSize = 15.sp, lineHeight = 21.sp,
                textDecoration = if (tache.faite) TextDecoration.LineThrough else null,
            )
            if (due != null) PuceEcheance(due)
        }
    }
}

/** The smart banners (the desktop's `render_banners`): password question, bullets → tasks. */
@Composable
private fun Bannieres(note: Note, edition: Edition) {
    EtatArchive(note, edition)
    val texte = edition.corps.text
    val idents = remember(texte) { Secrets.detecter(texte) }
    val question = idents.firstOrNull {
        val e = Secrets.empreinte(it.valeur)
        it.genre == Secrets.Genre.MOT_DE_PASSE && e !in note.secretsYes && e !in note.secretsNo
    }
    if (question != null) {
        val montre = question.valeur.take(3) + "•••"
        Bandeau(P.averti) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    if (Langue.anglais) "“$montre” looks like a password. Is it one?"
                    else "« $montre » ressemble à un mot de passe. Est-ce un mot de passe?",
                    color = P.texte, fontSize = 14.sp,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(t("Oui, le cacher"), primaire = true) {
                        edition.sale = true
                        edition.enregistrer()
                        Depot.repondreSecret(note.id, question.valeur, true)
                    }
                    Bouton(t("Non")) {
                        edition.sale = true
                        edition.enregistrer()
                        Depot.repondreSecret(note.id, question.valeur, false)
                    }
                }
            }
        }
    }
    LaunchedEffect(note.id) {
        delay(20_000)
        edition.banniereSujets = true
    }
    val sujets = remember(texte, edition.sujetsEcartes) { edition.sujets() }
    if (sujets != null && edition.banniereSujets) {
        val noms = sujets.joinToString(", ") { s -> s.tags.firstOrNull()?.let { "#$it" } ?: if (Langue.anglais) "“${s.titre}”" else "« ${s.titre} »" }
        Bandeau(P.tag) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    if (Langue.anglais) "This note covers ${sujets.size} topics ($noms). Split and refile?"
                    else "Cette note touche ${sujets.size} sujets ($noms). Séparer et reclasser?",
                    color = P.texte, fontSize = 14.sp,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(t("Séparer"), primaire = true) { edition.separerTout(sujets) }
                    Bouton(t("Plus tard")) { edition.sujetsEcartes = edition.sujetsEcartes + edition.cleSujets(sujets) }
                }
            }
        }
    }
    val liste = edition.totalPropose()
    if (liste != null) {
        val somme = Totaux.apercu(texte, liste, Langue.anglais)
        Bandeau(P.accent) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    if (Langue.anglais) "Several amounts found. Add the total below: $somme?" else "Plusieurs montants détectés. Ajouter le total en bas : $somme?",
                    color = P.texte, fontSize = 14.sp,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(t("Ajouter le total"), primaire = true) { edition.ajouterTotal(liste) }
                    Bouton(t("Non merci")) { Depot.refuserTotal(note.id) }
                }
            }
        }
        // One question at a time.
        return
    }
    val suite = edition.pucesProposees()
    if (suite != null) {
        val n = suite.last - suite.first + 1
        Bandeau(P.succes) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    if (Langue.anglais) "$n bullet points found. Make them tasks?" else "$n points détectés. En faire des tâches?",
                    color = P.texte, fontSize = 14.sp,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(t("Transformer"), primaire = true) {
                        edition.remplacer(Analyse.pucesEnTaches(edition.corps.text, suite))
                        Depot.annoncer(t("Transformé en tâches"))
                    }
                    Bouton(t("Non merci")) { edition.pucesEcartees = edition.pucesEcartees + suite.first }
                }
            }
        }
    }
}

/** Hashtags in the tag color, picture lines pale (the desktop's text decorations). */
private object TransfoNote : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val b = AnnotatedString.Builder(text)
        for (tg in Analyse.tags(text.text)) b.addStyle(SpanStyle(color = P.tag, fontWeight = FontWeight.Medium), tg.debut, tg.fin)
        var debut = 0
        for (l in Analyse.decoupeInclusive(text.text)) {
            if (Analyse.idImage(l) != null) b.addStyle(SpanStyle(color = P.textePale.copy(alpha = 0.6f), fontSize = 12.sp), debut, debut + l.trimEnd('\n').length)
            if (Totaux.estTotal(l)) b.addStyle(SpanStyle(color = P.accent, fontWeight = FontWeight.Bold), debut, debut + l.trimEnd('\n').length)
            debut += l.length
        }
        return TransformedText(b.toAnnotatedString(), OffsetMapping.Identity)
    }
}

/**
 * The note's text: hashtags colored, confirmed passwords covered by a frosted
 * pill (touch and hold shows it, a tap copies it), and a « Copier » pill of the
 * same height at the end of every credential line.
 */
@Composable
private fun Editeur(note: Note, edition: Edition) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(edition.id) { if (edition.nouvelle) runCatching { focus.requestFocus() } }
    LaunchedEffect(edition.prendreClavier) { if (edition.prendreClavier > 0) runCatching { focus.requestFocus() } }
    var mise by remember { mutableStateOf<TextLayoutResult?>(null) }
    val texte = edition.corps.text
    Box(Modifier.fillMaxWidth()) {
        if (texte.isEmpty()) {
            Text(t("Écris… #hashtag pour classer, - pour une liste"), color = P.textePale, fontSize = edition.taille.sp, lineHeight = TailleTexte.ligne(edition.taille))
        }
        ChampNote(edition.corps, edition.taille, P.texte,
            Modifier.fillMaxWidth().heightIn(min = 320.dp).focusRequester(focus), { mise = it }) {
            if (it.text != edition.corps.text) edition.sale = true
            edition.corps = it
        }
        val m = mise
        if (m != null && m.layoutInput.text.text == texte) {
            if (!edition.revelerCodes) Superpositions(note, texte, m)
            LignesDeCoupe(edition, texte, m)
        }
    }
}

private fun copier(ctx: Context, valeur: String, quoi: String) {
    val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    val clip = ClipData.newPlainText(quoi, valeur)
    // Android 13+: a password stays out of the clipboard preview.
    if (Build.VERSION.SDK_INT >= 24) {
        clip.description.extras = PersistableBundle().apply {
            putBoolean(if (Build.VERSION.SDK_INT >= 33) ClipDescription.EXTRA_IS_SENSITIVE else "android.content.extra.IS_SENSITIVE", true)
        }
    }
    cm.setPrimaryClip(clip)
    Depot.annoncer(if (Langue.anglais) "$quoi copied" else "$quoi copié")
}

/**
 * Where a multi-topic note would be cut (the desktop's cut lines): a dashed
 * line before each topic but the first, with scissors that cut it off.
 */
@Composable
private fun LignesDeCoupe(edition: Edition, texte: String, m: TextLayoutResult) {
    val sujets = remember(texte, edition.sujetsEcartes) { edition.sujets() } ?: return
    val densite = LocalDensity.current
    val debuts = remember(texte) {
        buildList {
            add(0)
            texte.forEachIndexed { i, c -> if (c == '\n') add(i + 1) }
        }
    }
    val ls = Analyse.lignes(texte)
    val haut = with(densite) { 28.dp.toPx() }
    for (s in sujets.drop(1)) {
        val l = s.lignes.first
        val off = debuts.getOrNull(l) ?: continue
        if (off > texte.length) continue
        val lv = m.getLineForOffset(off)
        val prevVide = l > 0 && ls.getOrNull(l - 1)?.isBlank() == true && lv > 0
        val y = if (prevVide) (m.getLineTop(lv - 1) + m.getLineBottom(lv - 1)) / 2 else m.getLineTop(lv)
        key("coupe", l) {
            Row(
                Modifier
                    .offset { IntOffset(0, (y - haut / 2).roundToInt()) }
                    .fillMaxWidth()
                    .height(28.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.size(28.dp).clip(formeRonde).clickable { edition.couper(s) },
                    contentAlignment = Alignment.Center,
                ) { Icon(Icones.ciseaux, t("Couper ici"), tint = P.tag, modifier = Modifier.size(16.dp)) }
                Canvas(Modifier.weight(1f).height(2.dp)) {
                    drawLine(
                        P.tag, Offset(0f, size.height / 2), Offset(size.width, size.height / 2),
                        strokeWidth = size.height, cap = androidx.compose.ui.graphics.StrokeCap.Round,
                        pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(8.dp.toPx(), 5.dp.toPx())),
                    )
                }
            }
        }
    }
}

/** What is drawn over the text (the desktop's `render_inline`): password pills and copy pills. */
@Composable
private fun Superpositions(note: Note, texte: String, m: TextLayoutResult) {
    val ctx = LocalContext.current
    val densite = LocalDensity.current
    val idents = remember(texte) { Secrets.detecter(texte) }
    val un = with(densite) { 1.dp.toPx() }
    // The copy pill's width (icon, « Copier », padding): a cut password leaves it this room.
    val largeurCopie = with(densite) { (if (Langue.anglais) 74.dp else 82.dp).toPx() }
    val largeur = m.size.width.toFloat()
    val lignesCopie = HashSet<Int>()
    // Where each password's copy pill goes (right after its cut pill), by line.
    val apresPilule = HashMap<Int, Float>()
    val debuts = remember(texte) {
        buildList {
            add(0)
            texte.forEachIndexed { i, c -> if (c == '\n') add(i + 1) }
        }
    }
    for ((k, c) in idents.withIndex()) {
        val e = Secrets.empreinte(c.valeur)
        val confirme = e in note.secretsYes
        if (c.genre == Secrets.Genre.MOT_DE_PASSE && !confirme) continue
        if (c.genre != Secrets.Genre.MOT_DE_PASSE && e in note.secretsNo) continue
        if (c.fin > texte.length) continue
        if (c.genre == Secrets.Genre.MOT_DE_PASSE) {
            // One pill per visual line the password spans.
            val l0 = m.getLineForOffset(c.debut)
            val l1 = m.getLineForOffset((c.fin - 1).coerceAtLeast(c.debut))
            for (l in l0..l1) {
                val x0 = if (l == l0) m.getHorizontalPosition(c.debut, true) else m.getLineLeft(l)
                val x1 = if (l == l1) m.getHorizontalPosition(c.fin, true).let { if (it <= x0) m.getLineRight(l) else it } else m.getLineRight(l)
                val haut = m.getLineTop(l) + un
                val h = m.getLineBottom(l) - m.getLineTop(l) - 2 * un
                val gauche = x0 - 2 * un
                var w = (x1 - x0) + 6 * un
                // The last piece stops short so its copy pill fits beside it, on screen.
                var coupe = false
                if (l == l1) {
                    val max = largeur - largeurCopie - 8 * un - gauche
                    if (w > max) {
                        w = max.coerceAtLeast(24 * un)
                        coupe = true
                        apresPilule[l] = gauche + w + 8 * un
                    }
                }
                key(k, l) {
                    // Under the pill, the page's own color: no letter shows at its rounded ends,
                    // nor (cut short) past it up to the edge.
                    Box(
                        Modifier
                            .offset { IntOffset(gauche.roundToInt(), m.getLineTop(l).roundToInt()) }
                            .size(
                                with(densite) { ((if (coupe) largeur - gauche else w)).coerceAtLeast(0f).toDp() },
                                with(densite) { (m.getLineBottom(l) - m.getLineTop(l)).toDp() },
                            )
                            .background(P.fil),
                    )
                    PiluleSecrete(
                        x = gauche, y = haut, largeur = w, hauteur = h,
                        graine = k * 7 + l,
                    ) { copier(ctx, c.valeur, t("Mot de passe")) }
                }
            }
        }
        // One copy pill per line, after its text.
        val li = debuts.indexOfLast { it <= c.debut }
        if (!lignesCopie.add(li)) continue
        val finLigne = debuts.getOrNull(li + 1)?.minus(1) ?: texte.length
        val lv = m.getLineForOffset(if (finLigne > debuts[li]) finLigne - 1 else finLigne)
        val quoi = when (c.genre) {
            Secrets.Genre.MOT_DE_PASSE -> t("Mot de passe")
            Secrets.Genre.COURRIEL -> t("Courriel")
            Secrets.Genre.UTILISATEUR -> t("Utilisateur")
        }
        key("c", k) {
            PiluleCopier(
                x = apresPilule[lv] ?: (m.getLineRight(lv) + 12 * un), y = m.getLineTop(lv) + un,
                hauteur = m.getLineBottom(lv) - m.getLineTop(lv) - 2 * un, largeurMax = m.size.width.toFloat(),
            ) { copier(ctx, c.valeur, quoi) }
        }
    }
}

/**
 * A hidden password: soft blurred smears drifting slowly *under* a frosted
 * pill, so they only show softened through the frost (the desktop's `blur()`,
 * with a real blur here: Modifier.blur, API 31+; radial gradients keep them soft below).
 * Touch and hold shows the password; a tap copies it.
 */
@Composable
private fun PiluleSecrete(x: Float, y: Float, largeur: Float, hauteur: Float, graine: Int, copier: () -> Unit) {
    val densite = LocalDensity.current
    var revele by remember { mutableStateOf(false) }
    val transition = rememberInfiniteTransition(label = "secret")
    val temps by transition.animateFloat(
        0f, 1f, infiniteRepeatable(tween(4000, easing = LinearEasing), RepeatMode.Restart), label = "flou",
    )
    Box(
        Modifier
            .offset { IntOffset(x.roundToInt(), y.roundToInt()) }
            .size(with(densite) { largeur.toDp() }, with(densite) { hauteur.toDp() })
            .clip(formePilule)
            .pointerInput(Unit) {
                detectTapGestures(
                    onPress = {
                        tryAwaitRelease()
                        revele = false
                    },
                    onLongPress = { revele = true },
                    onTap = { copier() },
                )
            },
    ) {
        if (!revele) {
            Box(Modifier.fillMaxSize().background(P.champ))
            Canvas(Modifier.fillMaxSize().blur(3.dp, BlurredEdgeTreatment.Rectangle)) {
                val w = size.width
                val h = size.height
                val marge = 8.dp.toPx()
                val n = ceil((w - 2 * marge) / 20.dp.toPx()).toInt().coerceAtLeast(2)
                val pas = (w - 2 * marge) / n
                val tau = (2 * PI).toFloat()
                for (i in 0 until n) {
                    val phase = i * 2.1f + graine
                    val cx = marge + i * pas + pas / 2 + sin(temps * tau + phase) * 2.5.dp.toPx()
                    val a = 0.75f + cos(temps * tau + phase) * 0.15f
                    val lw = (pas * 0.9f).coerceAtLeast(10.dp.toPx())
                    val lh = 10.dp.toPx()
                    val gris = if (P.clair) P.textePale else Color(0.85f, 0.85f, 0.85f)
                    drawOval(
                        Brush.radialGradient(
                            0f to gris.copy(alpha = a), 0.55f to gris.copy(alpha = a * 0.45f), 1f to gris.copy(alpha = 0f),
                            center = Offset(cx, h / 2), radius = lw / 2,
                        ),
                        topLeft = Offset(cx - lw / 2, h / 2 - lh / 2), size = Size(lw, lh),
                    )
                }
            }
            // The frost on top: the pill itself, see-through, softening what moves under it.
            Box(
                Modifier.fillMaxSize().background(P.champ.copy(alpha = 0.35f))
                    .border(0.6.dp, Color.White.copy(alpha = 0.10f), formePilule),
            )
        }
    }
}

/** The « Copier » pill at the end of a credential line, the hidden password's height. */
@Composable
private fun PiluleCopier(x: Float, y: Float, hauteur: Float, largeurMax: Float, copier: () -> Unit) {
    val densite = LocalDensity.current
    var largeur by remember { mutableIntStateOf(0) }
    Row(
        Modifier
            .offset { IntOffset(x.roundToInt().coerceAtMost((largeurMax - largeur).roundToInt()).coerceAtLeast(0), y.roundToInt()) }
            .onSizeChanged { largeur = it.width }
            .height(with(densite) { hauteur.toDp() })
            .clip(formePilule)
            .background(P.surface)
            .clickable(onClick = copier)
            .padding(horizontal = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icones.copier, null, tint = P.icone, modifier = Modifier.size(13.dp))
        Spacer(Modifier.width(5.dp))
        Text(t("Copier"), color = P.texte, fontSize = 12.sp, maxLines = 1)
    }
}

private fun Edition.archiver(regle: String) {
    enregistrer()
    Depot.archiver(id, regle)
}

@Composable
private fun MenusNote(note: Note, edition: Edition, ajouterPhoto: () -> Unit, supprimer: () -> Unit) {
    var assistant by remember(note.id) { mutableStateOf(false) }
    RaccourciAssistant(note, edition, assistant) { assistant = it }
    var menuArchive by remember(note.id) { mutableStateOf(false) }
    var actions by remember(note.id) { mutableStateOf(false) }
    val actif = note.echeanceArchive != null || note.archive == "done"
    val archive = if (Langue.anglais) "Archive settings" else "Archivage"
    val liste = edition.totalPropose()
    if (liste != null) {
        IconeBouton(Icones.somme, t("Ajouter le total"), P.iconeBarre, taille = 20.dp) { edition.ajouterTotal(liste) }
    } else {
        edition.pucesProposees()?.let { suite ->
            IconeBouton(Icones.taches, t("En faire une liste de tâches"), P.iconeBarre, taille = 20.dp) {
                edition.remplacer(Analyse.pucesEnTaches(edition.corps.text, suite))
            }
        }
    }
    remember(edition.corps.text, edition.sujetsEcartes) { edition.sujets() }?.let { sujets ->
        IconeBouton(Icones.ciseaux, t("Séparer"), P.iconeBarre, taille = 20.dp) { edition.separerTout(sujets) }
    }
    if (edition.archiveProposee(note)) {
        IconeBouton(Icones.sablier, archive, P.iconeBarre, taille = 20.dp) { menuArchive = true }
    }
    Box {
        IconeBouton(Icones.actions, if (Langue.anglais) "Note actions" else "Actions de la note", P.iconeBarre, taille = 20.dp) { actions = true }
        DropdownMenu(expanded = menuArchive, onDismissRequest = { menuArchive = false }) {
            @Composable fun choix(fr: String, en: String, regle: () -> String) {
                DropdownMenuItem(text = { Text(if (Langue.anglais) en else fr) }, onClick = {
                    menuArchive = false
                    edition.archiver(regle())
                })
            }
            if (note.archivee()) {
                choix("Restaurer", "Restore") { "off" }
            } else {
                choix("Archiver maintenant", "Archive now") { "at:${System.currentTimeMillis()}" }
                choix("Dans 24 h", "In 24 hours") { "at:${System.currentTimeMillis() + 86_400_000}" }
                choix("Dans 7 jours", "In 7 days") { "at:${System.currentTimeMillis() + 604_800_000}" }
                if (!note.archive.startsWith("done") && Analyse.taches(edition.corps.text).isNotEmpty()) {
                    choix("24 h après la dernière case cochée", "24 hours after all tasks are done") { "done" }
                }
                if (actif) choix("Annuler l’archivage", "Cancel schedule") { "off" }
            }
        }
        DropdownMenu(expanded = actions, onDismissRequest = { actions = false }) {
            @Composable fun action(icone: ImageVector, nom: String, clic: () -> Unit) {
                DropdownMenuItem(text = { Text(nom) }, leadingIcon = { Icon(icone, null) }, onClick = {
                    actions = false
                    clic()
                })
            }
            action(Icones.partager, partageTexte("Partager", "Share")) {
                edition.enregistrer()
                Partages.creer(note.copy(title=edition.titre, body=edition.corps.text))
            }
            action(Icones.etincelles, if (Langue.anglais) "Worth remembering" else "À retenir") { assistant = true }
            action(Icones.sablier, archive) { menuArchive = true }
            action(Icones.ajouterImage, t("Ajouter une photo"), ajouterPhoto)
            action(Icones.somme, t("Faire le total des montants")) { edition.boutonTotal() }
            action(Icones.taches, t("En faire une liste de tâches")) { edition.boutonListe() }
            action(Icones.ciseaux, t("Séparer en notes (ou la sélection)")) { edition.boutonCiseaux() }
            action(if (note.pinned) Icones.desepingler else Icones.epingle,
                if (!note.pinned) t("Épingler") else if (Langue.anglais) "Unpin" else "Désépingler") {
                edition.enregistrer()
                if (Depot.m.note(note.id) != null) Depot.epingler(note.id)
            }
            action(Icones.corbeille, t("Mettre à la corbeille"), supprimer)
        }
    }
}

@Composable
private fun EtatArchive(note: Note, edition: Edition) {
    val date = note.echeanceArchive
    val statut = when {
        note.archivee() -> if (Langue.anglais) "Archived note" else "Note archivée"
        date != null -> (if (Langue.anglais) "Scheduled for " else "Archivage prévu le ") + dateLongue(date)
        note.archive == "done" -> if (Langue.anglais) "Archive 24 hours after all tasks are done" else "Archivage 24 h après la dernière case cochée"
        edition.archiveProposee(note) ->
            if (Langue.anglais) "One-time list? Archive 24 hours after all tasks are done?" else "Liste ponctuelle? Archiver 24 h après la dernière case cochée?"
        else -> return
    }
    Bandeau(P.accent) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(statut, color = P.texte, fontSize = 14.sp)
            if (note.archive.isEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(if (Langue.anglais) "Yes" else "Oui", primaire = true) { edition.archiver("done") }
                    Bouton(if (Langue.anglais) "No thanks" else "Non merci") { edition.archiver("off") }
                }
            } else {
                Bouton(if (note.archivee()) t("Restaurer") else if (Langue.anglais) "Cancel schedule" else "Annuler l’archivage") {
                    edition.archiver("off")
                }
            }
        }
    }
}

@Composable
internal fun ChampNote(corps: TextFieldValue, taille: Int, couleur: androidx.compose.ui.graphics.Color,
                       modifier: Modifier, mise: (TextLayoutResult) -> Unit = {}, changer: (TextFieldValue) -> Unit) {
    BasicTextField(
        corps,
        {
            var v = it
            if (v.text != corps.text) {
                // Enter after "- item" under a task: that line becomes a task too.
                if (v.text.length > corps.text.length && v.selection.collapsed) {
                    Analyse.apresEntree(v.text, v.selection.start)?.let { (t, c) ->
                        v = TextFieldValue(t, TextRange(c))
                    }
                }
            }
            changer(v)
        },
        textStyle = TextStyle(color = couleur, fontSize = taille.sp, lineHeight = TailleTexte.ligne(taille)),
        cursorBrush = SolidColor(P.accent),
        visualTransformation = TransfoNote,
        onTextLayout = mise,
        modifier = modifier,
    )
}
