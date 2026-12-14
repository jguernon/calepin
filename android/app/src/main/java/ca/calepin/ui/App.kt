package ca.calepin.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Analyse
import ca.calepin.Depot
import ca.calepin.Echeances
import ca.calepin.Filtre
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Onglet
import ca.calepin.Secrets
import ca.calepin.Synchro
import ca.calepin.Vue
import ca.calepin.t
import dev.chrisbanes.haze.rememberHazeState
import kotlinx.coroutines.delay
import java.time.LocalDate
import java.time.LocalDateTime

/** The phone layout of the desktop (src/ui/app.rs, `compact`): one column, the rail in a drawer. */
@Composable
fun App() {
    val flou = rememberHazeState()
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().sourceFlou(flou, FLOU_FOND, z = 0f).background(P.fond))
        CompositionLocalProvider(LocalFlou provides flou) {
            val id = Depot.ouverte
            val note = if (Depot.vue == Vue.NOTES) Depot.note(id) else null
            // The open note's text and title, shared by its bar and its page.
            val edition = remember(note?.id) { note?.let { Edition(it) } }
            LaunchedEffect(note == null, id) { if (note == null && id != null && Depot.vue == Vue.NOTES) Depot.ouverte = null }

            BackHandler(enabled = Depot.tiroir) { Depot.tiroir = false }
            BackHandler(enabled = !Depot.tiroir && edition != null) {
                edition?.enregistrer()
                Depot.ouverte = null
            }
            BackHandler(enabled = !Depot.tiroir && edition == null && Depot.vue != Vue.NOTES) { Depot.vue = Vue.NOTES }
            BackHandler(enabled = !Depot.tiroir && edition == null && Depot.vue == Vue.NOTES && Depot.filtre != Filtre.Toutes) {
                Depot.filtre = Filtre.Toutes
            }

            Scaffold(
                containerColor = Color.Transparent,
                topBar = { if (edition != null && note != null) BarreNote(note, edition) else BarrePrincipale() },
                bottomBar = { BarreScore() },
                floatingActionButton = {
                    if (edition == null && Depot.vue != Vue.REGLAGES && Depot.vue != Vue.CORBEILLE) {
                        BoutonNouveau { Depot.nouvelle() }
                    }
                },
            ) { marges ->
                Box(Modifier.fillMaxSize().padding(top = marges.calculateTopPadding()).background(P.fil).sourceFlou(flou, FLOU_LISTE)) {
                    when {
                        // The note stops above the bar (its text field scrolls on its own).
                        edition != null && note != null -> Box(Modifier.padding(bottom = marges.calculateBottomPadding())) { EcranNote(note, edition) }
                        Depot.vue == Vue.NOTES -> EcranListe()
                        Depot.vue == Vue.TACHES -> EcranTaches()
                        Depot.vue == Vue.BOUCLES -> EcranBoucles()
                        Depot.vue == Vue.PHOTOS -> EcranPhotos()
                        Depot.vue == Vue.CORBEILLE -> EcranCorbeille()
                        Depot.vue == Vue.REGLAGES -> EcranReglages()
                    }
                }
            }
            Tiroir()
        }
    }
}

// ------------------------------------------------------------ top bar

@Composable
private fun BarrePrincipale() {
    val titre = when (Depot.vue) {
        Vue.TACHES -> t("Tâches")
        Vue.BOUCLES -> t("Boucles ouvertes")
        Vue.PHOTOS -> t("Photos")
        Vue.CORBEILLE -> t("Corbeille")
        Vue.REGLAGES -> t("Réglages")
        Vue.NOTES -> when (val f = Depot.filtre) {
            Filtre.Toutes -> "Calepin"
            is Filtre.Tag -> "#${f.nom}"
            is Filtre.Dossier -> f.chemin
        }
    }
    var vider by remember { mutableStateOf(false) }
    BarreHaut(
        navigationIcon = { IconeBouton(Icones.menu, t("Menu"), P.iconeBarre) { Depot.tiroir = true } },
        title = { Text(titre, fontWeight = FontWeight.Bold, fontSize = 22.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        actions = {
            if (Depot.vue == Vue.CORBEILLE && Depot.corbeille.isNotEmpty()) {
                TextButton(shape = formeBouton, onClick = { vider = true }) { Text(t("Vider la corbeille"), color = P.danger) }
            }
        },
    )
    if (vider) {
        Confirmation(
            titre = t("Vider la corbeille ?"),
            texte = if (Langue.anglais) "Delete ${Depot.corbeille.size} note(s) forever?" else "Supprimer ${Depot.corbeille.size} note(s) pour toujours ?",
            action = t("Vider"),
            fermer = { vider = false },
        ) { Depot.viderCorbeille() }
    }
}

/** A confirmation dialog (Jasette's PoubelleUi): the action in red. */
@Composable
fun Confirmation(titre: String, texte: String, action: String, fermer: () -> Unit, confirmer: () -> Unit) {
    androidx.compose.material3.AlertDialog(
        onDismissRequest = fermer,
        containerColor = P.menu,
        title = { Text(titre, color = P.texteFort) },
        text = { Text(texte, color = P.texte) },
        confirmButton = {
            TextButton(onClick = {
                fermer()
                confirmer()
            }) { Text(action, color = P.danger) }
        },
        dismissButton = { TextButton(onClick = fermer) { Text(t("Annuler")) } },
    )
}

// ------------------------------------------------------------ score bar

/** The desktop's bottom bar: words (rolling like an odometer, « +N » on a gain), tasks, toast, sync. */
@Composable
private fun BarreScore() {
    val notes = Depot.notes
    val mots = remember(notes) { notes.sumOf { Analyse.mots(it.title) + Analyse.mots(it.body) } }
    val taches = remember(notes) { notes.flatMap { Analyse.taches(it.body) } }
    val faites = taches.count { it.faite }
    // The shown count rolls toward the real one (the desktop's animate_score).
    var affiche by remember { mutableStateOf(mots.toDouble()) }
    var gain by remember { mutableStateOf<Pair<Int, Long>?>(null) }
    var avant by remember { mutableStateOf(mots) }
    LaunchedEffect(mots) {
        if (mots > avant && avant > 0) gain = (mots - avant) to System.currentTimeMillis()
        avant = mots
        while (true) {
            val diff = mots - affiche
            if (kotlin.math.abs(diff) < 0.5) {
                affiche = mots.toDouble()
                break
            }
            val suivant = affiche + diff * 0.12 + Math.signum(diff) * 0.4
            affiche = if (Math.signum(mots - suivant) != Math.signum(diff)) mots.toDouble() else suivant
            delay(16)
        }
    }
    var fondu by remember { mutableStateOf(0f) }
    LaunchedEffect(gain) {
        val g = gain ?: return@LaunchedEffect
        while (true) {
            val e = (System.currentTimeMillis() - g.second) / 1800f
            if (e >= 1f) {
                fondu = 0f
                break
            }
            fondu = 1f - e
            delay(32)
        }
    }
    LaunchedEffect(Depot.toastNo) {
        if (Depot.toast != null) {
            delay(2600)
            Depot.toast = null
        }
    }
    // The sync line refreshes every second.
    var etat by remember { mutableStateOf("") }
    LaunchedEffect(Unit) {
        while (true) {
            etat = etatSynchro()
            delay(1000)
        }
    }
    // Like Jasette's bottom bar: a full-width panel floating over the content,
    // which scrolls underneath, blurred.
    val (heure, appareils) = etat.split(" · ", limit = 2).let { it[0] to it.getOrNull(1) }
    Column(
        Modifier.fillMaxWidth().barreFloutee()
            .drawBehind { drawLine(P.traitFin, Offset(0f, 0f), Offset(size.width, 0f), 1.dp.toPx()) }
            .navigationBarsPadding(),
    ) {
        Row(
            Modifier.fillMaxWidth().height(68.dp).padding(horizontal = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Icon(Icones.crayon, null, tint = P.accent, modifier = Modifier.size(15.dp))
                    Text(entier(kotlin.math.round(affiche).toInt().coerceAtLeast(0)), color = P.texteFort, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Text(t("mots"), color = P.textePale, fontSize = 14.sp)
                    val g = gain
                    if (g != null && fondu > 0f) {
                        Text("+${g.first}", color = P.succes.copy(alpha = fondu), fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Icon(Icones.caseCochee, null, tint = P.succes, modifier = Modifier.size(15.dp))
                    Text("${entier(faites)}/${entier(taches.size)}", color = P.texteFort, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Text(t("tâches"), color = P.textePale, fontSize = 14.sp)
                }
            }
            Spacer(Modifier.weight(1f))
            val toast = Depot.toast
            if (toast != null) {
                Text(
                    toast, color = P.texteFort, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.clip(forme(6.dp)).background(P.choisi).padding(horizontal = 10.dp, vertical = 2.dp),
                )
            } else if (etat.isNotEmpty()) {
                Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Icon(Icones.synchro, null, tint = P.textePale, modifier = Modifier.size(12.dp))
                        Text(heure, color = P.textePale, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    if (appareils != null) {
                        Text(appareils + " " + t("appareil(s)"), color = P.textePale, fontSize = 13.sp, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** The sync line (the desktop's `sync_status`), short for a phone. */
fun etatSynchro(): String {
    if (Synchro.coffre(Depot.m) == null) return ""
    val st = Synchro.etat
    val p = st.split(' ', limit = 4)
    return when (p.firstOrNull()) {
        "ok" -> "${t("Synchro")} ${p.getOrElse(3) { "" }} · ${p.getOrElse(1) { "0" }}/${p.getOrElse(2) { "0" }}"
        "err" -> t("Synchro : erreur")
        else -> t("Cherche…")
    }
}

// ------------------------------------------------------------ drawer

/** The rail in a drawer (the desktop's phone layout), on Jasette's frosted glass. */
@Composable
private fun Tiroir() {
    AnimatedVisibility(Depot.tiroir, enter = fadeIn(tween(180)), exit = fadeOut(tween(160))) {
        Box(
            Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.3f))
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { Depot.tiroir = false },
        )
    }
    AnimatedVisibility(
        Depot.tiroir,
        enter = slideInHorizontally(tween(220)) { -it },
        exit = slideOutHorizontally(tween(180)) { -it },
    ) {
        Column(
            Modifier.width(300.dp).fillMaxHeight()
                .verreTiroir()
                .drawBehind { drawLine(P.traitFin, Offset(size.width, 0f), Offset(size.width, size.height), 1.dp.toPx()) }
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                .statusBarsPadding().navigationBarsPadding()
                .padding(horizontal = 10.dp),
        ) {
            ContenuTiroir()
        }
    }
}

@Composable
private fun androidx.compose.foundation.layout.ColumnScope.ContenuTiroir() {
    fun aller(v: Vue, f: Filtre? = null) {
        Depot.vue = v
        if (f != null) {
            Depot.filtre = f
            Depot.onglet = Onglet.NOTES
        }
        Depot.ouverte = null
        Depot.tiroir = false
    }
    val v = Depot.vue
    val ouvertes = Depot.notes.sumOf { n -> Analyse.taches(n.body).count { !it.faite } }
    val nbPhotos = Depot.images.filterKeys { k -> Depot.notes.any { it.id == k } }.values.sumOf { it.size }
    // Lined up with the drawer items below (no icon).
    Row(Modifier.padding(start = 10.dp, top = 16.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text("Calepin", color = P.texteFort, fontSize = 21.sp, fontWeight = FontWeight.Bold)
    }
    ElementTiroir(Icones.carnet, t("Toutes les notes"), Depot.notes.size, v == Vue.NOTES && Depot.filtre == Filtre.Toutes) {
        aller(Vue.NOTES, Filtre.Toutes)
    }
    ElementTiroir(Icones.taches, t("Tâches"), ouvertes, v == Vue.TACHES) { aller(Vue.TACHES) }
    val recentes = remember(Depot.notes) { Boucles.recentes(Depot.notes).size }
    ElementTiroir(Icones.boucles, t("Boucles ouvertes"), recentes, v == Vue.BOUCLES) { aller(Vue.BOUCLES) }
    ElementTiroir(Icones.photos, t("Photos"), nbPhotos, v == Vue.PHOTOS) { aller(Vue.PHOTOS) }
    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(top = 8.dp)) {
        if (Depot.dossiers.isNotEmpty()) {
            TitreSection(t("Dossiers"))
            for ((f, n) in Depot.dossiers) {
                val profondeur = f.count { it == '/' }
                ElementTiroir(
                    Icones.dossier, f.substringAfterLast('/'), n, v == Vue.NOTES && Depot.filtre == Filtre.Dossier(f),
                    retrait = profondeur * 14,
                ) { aller(Vue.NOTES, Filtre.Dossier(f)) }
            }
        }
        if (Depot.hashtags.isNotEmpty()) {
            TitreSection("Hashtags")
            for ((tag, n) in Depot.hashtags.take(60)) {
                ElementTiroir(Icones.diese, tag, n, v == Vue.NOTES && Depot.filtre == Filtre.Tag(tag)) { aller(Vue.NOTES, Filtre.Tag(tag)) }
            }
        }
    }
    HorizontalDivider(color = P.traitFin, modifier = Modifier.padding(vertical = 4.dp))
    ElementTiroir(Icones.corbeille, t("Corbeille"), Depot.corbeille.size.takeIf { it > 0 }, v == Vue.CORBEILLE) { aller(Vue.CORBEILLE) }
    ElementTiroir(Icones.reglages, t("Réglages"), null, v == Vue.REGLAGES) { aller(Vue.REGLAGES) }
    Spacer(Modifier.height(8.dp))
}

/** A row of the rail (the desktop's `nav_item`). */
@Composable
private fun ElementTiroir(icone: ImageVector, libelle: String, compte: Int?, actif: Boolean, retrait: Int = 0, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clip(forme(10.dp)).background(if (actif) P.choisi.copy(alpha = 0.85f) else Color.Transparent)
            .clickable(onClick = onClick).padding(start = (10 + retrait).dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icone, null, tint = if (actif) P.texteFort else P.icone, modifier = Modifier.size(19.dp))
        Spacer(Modifier.width(12.dp))
        Text(
            libelle, color = if (actif) P.texteFort else P.texte, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        if (compte != null) Text(compte.toString(), color = P.textePale, fontSize = 13.sp)
    }
}

// ------------------------------------------------------------ notes list

/** The list column (the desktop's `render_list`): Notes | Échéances, header, search, rows. */
@Composable
private fun EcranListe() {
    val auj = LocalDate.now()
    val elements = remember(Depot.notes) { elementsEcheances(Depot.notes, auj) }
    val urgents = elements.count { e -> !e.faite && e.due?.let { Echeances.lire(it) }?.first?.let { !it.isAfter(auj) } == true }
    Column(Modifier.fillMaxSize().background(P.liste)) {
        Column(Modifier.padding(start = 14.dp, end = 14.dp, top = 14.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Segments {
                Segment(Icones.carnet, t("Notes"), Depot.onglet == Onglet.NOTES) { Depot.onglet = Onglet.NOTES }
                Segment(Icones.calendrier, t("Échéances"), Depot.onglet == Onglet.ECHEANCES, badge = urgents) { Depot.onglet = Onglet.ECHEANCES }
            }
            if (Depot.onglet == Onglet.NOTES) {
                val entete = when (val f = Depot.filtre) {
                    Filtre.Toutes -> t("Toutes les notes")
                    is Filtre.Tag -> "#${f.nom}"
                    is Filtre.Dossier -> f.chemin
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        entete, color = P.texteFort, fontSize = 18.sp, fontWeight = FontWeight.Bold,
                        maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(start = 12.dp).weight(1f),
                    )
                    // The clock: the list as the timeline (blue while on).
                    Box(Modifier.clip(formeRonde).background(if (Depot.horloge) P.accent.copy(alpha = 0.18f) else Color.Transparent)) {
                        IconeBouton(Icones.horloge, t("Ligne du temps"), if (Depot.horloge) P.accent else P.icone) { Depot.horloge = !Depot.horloge }
                    }
                }
                ChampFiltre(Depot.recherche) { Depot.recherche = it }
            }
        }
        if (Depot.onglet == Onglet.ECHEANCES) ListeEcheances(elements)
        else AnimatedContent(
            Depot.horloge, label = "horloge",
            transitionSpec = {
                (fadeIn(tween(260)) + slideInHorizontally(tween(260)) { if (targetState) -it / 6 else it / 6 }) togetherWith
                    fadeOut(tween(160))
            },
        ) { horloge -> if (horloge) EcranLigneDuTemps(filtrees()) else ListeNotes() }
    }
}

private fun filtrees(): List<Note> {
    val q = Depot.recherche.trim().lowercase()
    return Depot.notes.filter { n ->
        when (val f = Depot.filtre) {
            Filtre.Toutes -> true
            is Filtre.Tag -> f.nom in Analyse.hashtags("${n.title}\n${n.body}")
            is Filtre.Dossier -> n.folder == f.chemin || n.folder.startsWith(f.chemin + "/")
        }
    }.filter { q.isEmpty() || it.title.lowercase().contains(q) || it.body.lowercase().contains(q) }
}

@Composable
private fun ListeNotes() {
    val notes = filtrees()
    val etat = rememberLazyListState()
    LazyColumn(Modifier.fillMaxSize().ombreHaut(etat), state = etat) {
        if (notes.isEmpty()) {
            item { Text(t("Aucune note"), color = P.textePale, fontSize = 14.sp, modifier = Modifier.padding(32.dp)) }
        }
        itemsIndexed(notes, key = { _, n -> n.id }) { _, n -> RangeeNote(n) }
        // Room for the floating button.
        item { Spacer(Modifier.height(170.dp)) }
    }
}

/** A row of the list: title, date, a one-line preview (passwords masked), folder and tasks. */
@Composable
private fun RangeeNote(n: Note) {
    val apercu = remember(n.body, n.secretsYes) {
        Secrets.masquer(n.body.split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ").take(120), n.secretsYes)
    }
    val taches = remember(n.body) { Analyse.taches(n.body) }
    Column(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp).clip(forme(10.dp))
            .clickable { Depot.ouvrir(n.id) }.padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (n.pinned) {
                Icon(Icones.epingle, null, tint = P.averti, modifier = Modifier.size(13.dp))
                Spacer(Modifier.width(6.dp))
            }
            Text(
                n.titreAffiche.ifEmpty { t("Nouvelle note") }, color = P.texteFort, fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
                maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            Text(dateCourte(n.modified), color = P.textePale, fontSize = 12.sp)
        }
        if (apercu.isNotEmpty()) Text(apercu, color = P.apercu, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (taches.isNotEmpty() || n.folder.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                if (n.folder.isNotEmpty()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icones.dossier, null, tint = P.textePale, modifier = Modifier.size(12.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(n.folder, color = P.textePale, fontSize = 12.sp, maxLines = 1)
                    }
                }
                if (taches.isNotEmpty()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icones.caseCochee, null, tint = P.textePale, modifier = Modifier.size(12.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("${taches.count { it.faite }}/${taches.size}", color = P.textePale, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------ due

/** A task with its due date (the desktop's `DueItem`, tasks only: no Claude points here). */
data class ElementEcheance(val noteId: String, val titreNote: String, val texte: String, val due: String?, val faite: Boolean, val ligne: Int)

/** Every task of every note, earliest due first, undated last (the desktop's `due_items`). */
fun elementsEcheances(notes: List<Note>, auj: LocalDate): List<ElementEcheance> =
    notes.flatMap { n ->
        Analyse.taches(n.body).map { ElementEcheance(n.id, n.titreAffiche, it.texte, Echeances.dansTexte(it.texte, auj), it.faite, it.ligne) }
    }.sortedWith { a, b ->
        when {
            a.due != null && b.due != null -> a.due.compareTo(b.due)
            a.due != null -> -1
            b.due != null -> 1
            else -> 0
        }
    }

@Composable
private fun ListeEcheances(elements: List<ElementEcheance>) {
    val auj = LocalDate.now()
    val maintenant = LocalDateTime.now()
    val finSemaine = auj.plusDays(7)
    fun groupe(e: ElementEcheance): Int {
        if (e.faite) return 6
        val (d, _) = e.due?.let { Echeances.lire(it) } ?: return 5
        return when {
            Echeances.enRetard(e.due, maintenant) -> 0
            d == auj -> 1
            d == auj.plusDays(1) -> 2
            !d.isAfter(finSemaine) -> 3
            else -> 4
        }
    }
    val titres = listOf(
        t("En retard") to P.danger,
        t("Aujourd'hui") to P.averti,
        t("Demain") to P.accent,
        t("Cette semaine") to P.accent,
        t("Plus tard") to P.textePale,
        t("Sans date") to P.textePale,
        t("Fait") to P.succes,
    )
    val groupes = List(7) { mutableListOf<ElementEcheance>() }
    elements.forEach { groupes[groupe(it)].add(it) }
    val etat = rememberLazyListState()
    LazyColumn(Modifier.fillMaxSize().ombreHaut(etat).padding(horizontal = 14.dp), state = etat) {
        if (elements.isEmpty()) {
            item {
                Text(
                    t("Rien d'échu. Les tâches - [ ] avec une date (« demain », « vendredi 17 h », « 15 déc ») apparaissent ici."),
                    color = P.textePale, fontSize = 14.sp, modifier = Modifier.padding(16.dp),
                )
            }
        }
        groupes.forEachIndexed { g, liste ->
            if (liste.isEmpty()) return@forEachIndexed
            val (titre, couleur) = titres[g]
            item(key = "g$g") {
                Row(Modifier.padding(start = 8.dp, top = 14.dp, bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(titre.uppercase(), color = couleur, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    Text(liste.size.toString(), color = P.textePale, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                }
            }
            itemsIndexed(liste.take(if (g == 6) 30 else 500), key = { _, e -> "e${e.noteId}-${e.ligne}" }) { _, e -> RangeeEcheance(e) }
        }
        item { Spacer(Modifier.height(170.dp)) }
    }
}

@Composable
private fun RangeeEcheance(e: ElementEcheance) {
    Row(
        Modifier.fillMaxWidth().clip(forme(8.dp)).clickable { Depot.ouvrir(e.noteId) }.padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Box(Modifier.size(28.dp).clip(forme(6.dp)).clickable { Depot.basculerTache(e.noteId, e.ligne) }, contentAlignment = Alignment.Center) {
            Icon(
                if (e.faite) Icones.caseCochee else Icones.caseVide, null,
                tint = if (e.faite) P.succes else P.icone, modifier = Modifier.size(19.dp),
            )
        }
        Spacer(Modifier.width(8.dp))
        Column(Modifier.weight(1f).padding(top = 3.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            // Long tasks wrap, aligned under their first line.
            Text(
                e.texte, color = if (e.faite) P.textePale else P.texteFort, fontSize = 15.sp,
                textDecoration = if (e.faite) androidx.compose.ui.text.style.TextDecoration.LineThrough else null,
            )
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (e.due != null) PuceEcheance(e.due)
                Text(e.titreNote, color = P.textePale, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
