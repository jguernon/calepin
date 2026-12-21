package ca.calepin.ui

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import kotlinx.coroutines.launch
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ca.calepin.Analyse
import ca.calepin.Depot
import ca.calepin.FiltreTaches
import ca.calepin.ImageInfo
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Secrets
import ca.calepin.t
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

// ------------------------------------------------------------ pictures

private val cacheImages = LruCache<String, ImageBitmap>(48)

/** A note's picture (its scribbles burnt in), loaded off the main thread at about [cote] px. */
@Composable
fun Vignette(info: ImageInfo, modifier: Modifier, ajuster: Boolean = false, cote: Int = 1080) {
    val cle = "${info.id}@${info.modified}@$cote"
    val image by produceState(cacheImages.get(cle), cle) {
        if (value != null) return@produceState
        value = withContext(Dispatchers.IO) {
            val f = Depot.m.cheminImage(info.id).takeIf { it.isFile } ?: Depot.m.cheminOriginal(info.id)
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(f.path, o)
            var k = 1
            while (maxOf(o.outWidth, o.outHeight) / (k * 2) >= cote) k *= 2
            BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = k })?.asImageBitmap()
        }?.also { cacheImages.put(cle, it) }
    }
    val img = image
    if (img == null) {
        Box(modifier.background(P.surface).let { if (ajuster) it.aspectRatio(4f / 3f) else it })
    } else {
        Image(
            img, null,
            contentScale = if (ajuster) ContentScale.FillWidth else ContentScale.Crop,
            modifier = modifier.background(P.surface).let { if (ajuster) it.aspectRatio(img.width.toFloat() / img.height) else it },
        )
    }
}

// ------------------------------------------------------------ tasks

/** Every task grouped by note, with À faire / Faites / Toutes (the desktop's `render_tasks`). */
@Composable
fun EcranTaches() {
    val f = Depot.filtreTaches
    val toutes = Depot.notes.flatMap { Analyse.taches(it.body) }
    val pct = if (toutes.isEmpty()) 0f else toutes.count { it.faite }.toFloat() / toutes.size
    var nouvelle by remember { mutableStateOf("") }
    val groupes = Depot.notes.mapNotNull { n ->
        val l = Analyse.taches(n.body).filter {
            when (f) {
                FiltreTaches.A_FAIRE -> !it.faite
                FiltreTaches.FAITES -> it.faite
                FiltreTaches.TOUTES -> true
            }
        }
        if (l.isEmpty()) null else n to l
    }
    val etat = rememberLazyListState()
    Column(Modifier.fillMaxSize().background(P.fil).padding(start = 14.dp, end = 14.dp, top = 14.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((v, nom) in listOf(FiltreTaches.A_FAIRE to t("À faire"), FiltreTaches.FAITES to t("Faites"), FiltreTaches.TOUTES to t("Toutes"))) {
                Text(
                    nom, color = if (f == v) P.texteFort else P.texte, fontSize = 14.sp,
                    modifier = Modifier.clip(forme(8.dp)).background(if (f == v) P.choisi else P.surface)
                        .clickable { Depot.filtreTaches = v }.padding(horizontal = 14.dp, vertical = 7.dp),
                )
            }
        }
        // The progress bar (done / all).
        Box(Modifier.fillMaxWidth().height(6.dp).clip(formePilule).background(P.surface)) {
            Box(Modifier.fillMaxWidth(pct).fillMaxHeight().clip(formePilule).background(P.succes))
        }
        Row(Modifier.fillMaxWidth().champRond().padding(horizontal = 14.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icones.plus, null, tint = P.textePale, modifier = Modifier.size(17.dp))
            Spacer(Modifier.width(8.dp))
            Box(Modifier.weight(1f)) {
                if (nouvelle.isEmpty()) Text(t("Nouvelle tâche…"), color = P.textePale, fontSize = 15.sp)
                BasicTextField(
                    nouvelle, { nouvelle = it.replace("\n", "") }, singleLine = true,
                    textStyle = TextStyle(color = P.texteFort, fontSize = 15.sp),
                    cursorBrush = SolidColor(P.accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = {
                        if (nouvelle.isNotBlank()) Depot.ajouterTache(nouvelle.trim())
                        nouvelle = ""
                    }),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth().ombreHaut(etat), state = etat, verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (groupes.isEmpty()) {
                item {
                    Text(
                        if (f == FiltreTaches.FAITES) t("Aucune tâche faite pour l'instant") else t("Rien à faire. Bravo!"),
                        color = P.textePale, fontSize = 15.sp, modifier = Modifier.padding(8.dp),
                    )
                }
            }
            items(groupes, key = { it.first.id }) { (n, l) ->
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(
                        Modifier.clip(forme(8.dp)).clickable { Depot.ouvrir(n.id) }.padding(horizontal = 4.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icones.carnet, null, tint = P.icone, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(8.dp))
                        Text(n.titreAffiche.ifEmpty { t("Nouvelle note") }, color = P.texteFort, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    for (tache in l) {
                        key(tache.texte, tache.ligne) {
                            RangeeTache(tache, auBas = { Depot.tacheAuBas(n.id, tache.ligne) }) { Depot.basculerTache(n.id, tache.ligne) }
                        }
                    }
                }
            }
            item { Spacer(Modifier.height(170.dp)) }
        }
    }
}

// ------------------------------------------------------------ timeline

/** Notes by month and day, as cards (the desktop's `render_timeline`, phone layout),
 *  with the month scrubber on the right edge: drag it to slide through the years.
 *  [bas]: the bottom bar's height; the scrubber ends above it and the + button. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EcranLigneDuTemps(montrees: List<Note>, bas: Dp) {
    val notes = montrees.sortedByDescending { it.modified }
    val mois = notes.groupBy { local(it.modified).let { d -> d.year to d.monthValue } }
    val etat = rememberLazyListState()
    // Where each month starts in the list, and how many items there are (for the scrubber).
    val reperes = remember(notes) {
        var i = 0
        val r = mutableListOf<Repere>()
        for ((cle, ns) in mois) {
            r += Repere(i, cle.first, cle.second, ns.size)
            i += 1
            for ((_, duJour) in ns.groupBy { local(it.modified).toLocalDate() }) i += 1 + duJour.size
        }
        r to i + 1
    }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize().ombreHaut(etat).padding(start = 14.dp, end = 30.dp), state = etat) {
            if (notes.isEmpty()) item { Text(t("Aucune note"), color = P.textePale, modifier = Modifier.padding(16.dp)) }
            for ((cle, ns) in mois) {
                item(key = "m${cle.first}-${cle.second}") {
                    Text(
                        moisLibelle(cle.first, cle.second).replaceFirstChar { it.uppercase() }, color = P.texteFort, fontSize = 20.sp,
                        fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 14.dp, bottom = 8.dp, start = 4.dp),
                    )
                }
                for ((jour, duJour) in ns.groupBy { local(it.modified).toLocalDate() }) {
                    item(key = "j$jour") {
                        Text(jourLibelle(jour), color = P.accent, fontSize = 13.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(bottom = 6.dp, top = 4.dp, start = 4.dp))
                    }
                    items(duJour, key = { "c" + it.id }) { n -> Box(Modifier.padding(bottom = 6.dp)) { CarteNote(n, petite = true) } }
                }
            }
            item { Spacer(Modifier.height(170.dp)) }
        }
        if (reperes.first.size > 1) GlissiereMois(etat, reperes.first, reperes.second, Modifier.align(Alignment.TopEnd).padding(bottom = bas + 76.dp))
    }
}

/**
 * A note as a card, read at a glance (the desktop's `note_row`): title and date,
 * the first line of text, the pictures as small thumbnails, then the tasks as a
 * « Tâches 2/4 » pill with its bar, and the folder. [petite]: the timeline's,
 * a little smaller, with the hour (the day is above it).
 */
@Composable
fun CarteNote(n: Note, petite: Boolean = false, partage: String? = null, dateVisible: Boolean = true,
    ouvrir: () -> Unit = { if (Partages.partagee(n.id)) Partages.consulter(n.id) else Depot.ouvrir(n.id) }) {
    val corps = Partages.apercu(n.id) ?: n.body
    val apercu = remember(n.title, corps, n.secretsYes) { Secrets.masquer(Analyse.apercuLigne(n.titreAffiche, corps), n.secretsYes) }
    val taches = remember(corps) { Analyse.taches(corps) }
    val faites = taches.count { it.faite }
    val photos = Depot.images[n.id].orEmpty().filter { !it.deleted }
    val cote = if (petite) 34.dp else 40.dp
    Column(
        Modifier.fillMaxWidth().clip(forme(10.dp)).background(P.liste).clickable(onClick = ouvrir)
            .padding(horizontal = if (petite) 10.dp else 12.dp, vertical = if (petite) 8.dp else 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (partage != null || Partages.partagee(n.id)) {
                Icon(Icones.partager, partageTexte("Note partagée", "Shared note"), tint = P.accent, modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(6.dp))
            }
            if (n.pinned) {
                Icon(Icones.epingle, null, tint = P.averti, modifier = Modifier.size(13.dp))
                Spacer(Modifier.width(6.dp))
            }
            Text(
                n.titreAffiche.ifEmpty { t("Nouvelle note") }, color = P.texteFort, fontSize = if (petite) 15.sp else 16.sp,
                fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            if (dateVisible) Text(if (petite) heure(n.modified) else dateCourte(n.modified), color = P.textePale, fontSize = 12.sp)
        }
        if (partage != null) Text(partage, color = P.textePale, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (apercu.isNotEmpty()) {
            Text(apercu, color = P.apercu, fontSize = if (petite) 13.sp else 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (photos.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 2.dp)) {
                for (i in photos.take(4)) Vignette(i, Modifier.size(cote).clip(forme(6.dp)), cote = 160)
                if (photos.size > 4) {
                    Box(Modifier.size(cote).clip(forme(6.dp)).background(P.surface), contentAlignment = Alignment.Center) {
                        Text("+${photos.size - 4}", color = P.texte, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }
        if (taches.isNotEmpty() || n.folder.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 2.dp)) {
                if (taches.isNotEmpty()) {
                    // Blue while some remain, green once all are done.
                    val teinte = if (faites == taches.size) P.succes else P.accent
                    Row(
                        Modifier.clip(formeRonde).background(teinte.copy(alpha = 0.14f)).padding(horizontal = 8.dp, vertical = 3.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icones.caseCochee, null, tint = teinte, modifier = Modifier.size(12.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("${t("Tâches")} $faites/${taches.size}", color = teinte, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.width(7.dp))
                        Box(Modifier.size(36.dp, 4.dp).clip(formeRonde).background(teinte.copy(alpha = 0.25f))) {
                            Box(Modifier.fillMaxHeight().fillMaxWidth(faites.toFloat() / taches.size).clip(formeRonde).background(teinte))
                        }
                    }
                }
                if (n.folder.isNotEmpty()) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f, fill = false)) {
                        Icon(Icones.dossier, null, tint = P.textePale, modifier = Modifier.size(12.dp))
                        Spacer(Modifier.width(4.dp))
                        Text(n.folder, color = P.textePale, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------ photos

/** Every picture as a grid, searchable by its words and its note (the desktop's photos view, simplified). */
@Composable
fun EcranPhotos() {
    var q by remember { mutableStateOf("") }
    var ouverte by remember { mutableStateOf<ImageInfo?>(null) }
    val parNote = Depot.notes.associateBy { it.id }
    val toutes = Depot.images.values.flatten().filter { it.noteId in parNote }.sortedByDescending { it.created }
    val f = q.trim().lowercase()
    val photos = toutes.filter { i ->
        f.isEmpty() || i.words.any { it.contains(f) } || parNote[i.noteId]?.titreAffiche?.lowercase()?.contains(f) == true
    }
    Column(Modifier.fillMaxSize().background(P.fil).padding(horizontal = 14.dp)) {
        Box(Modifier.padding(vertical = 12.dp)) { ChampFiltre(q, t("Chercher (mots, note…)")) { q = it } }
        if (photos.isEmpty()) {
            Text(
                if (toutes.isEmpty()) t("Aucune photo. Ajoute-en une dans une note (bouton image en haut).") else t("Aucun résultat"),
                color = P.textePale, fontSize = 14.sp, modifier = Modifier.padding(16.dp),
            )
        }
        LazyVerticalGrid(GridCells.Fixed(3), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            items(photos, key = { it.id }) { i ->
                Vignette(i, Modifier.aspectRatio(1f).clip(forme(8.dp)).clickable { ouverte = i }, cote = 360)
            }
            item { Spacer(Modifier.height(170.dp)) }
        }
    }
    ouverte?.let { i -> Visionneuse(Depot.images[i.noteId]?.firstOrNull { it.id == i.id } ?: i, parNote[i.noteId]) { ouverte = null } }
}

/** A picture full size: its note, its words (add or remove), open the note. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Visionneuse(info: ImageInfo, note: Note?, fermer: () -> Unit) {
    var mot by remember { mutableStateOf("") }
    Dialog(onDismissRequest = fermer, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier.fillMaxWidth().padding(16.dp).flottant(16.dp).padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Vignette(info, Modifier.fillMaxWidth().clip(forme(10.dp)), ajuster = true)
            Text(note?.titreAffiche ?: "", color = P.texteFort, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (w in info.words) {
                    Text(
                        "#$w  ✕", color = Color.White, fontSize = 13.sp,
                        modifier = Modifier.clip(formePilule).background(Color.Black.copy(alpha = 0.45f))
                            .clickable { Depot.mettreAJourImage(info.copy(words = info.words - w)) }
                            .padding(horizontal = 9.dp, vertical = 3.dp),
                    )
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChampTexte(mot, t("Ajouter un mot…"), Modifier.weight(1f)) { mot = it }
                Bouton(t("Ajouter"), primaire = true) {
                    val w = mot.trim().trimStart('#').lowercase()
                    if (w.isNotEmpty() && w !in info.words) Depot.mettreAJourImage(info.copy(words = info.words + w))
                    mot = ""
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                if (note != null) {
                    TextButton(onClick = {
                        fermer()
                        Depot.ouvrir(note.id)
                    }) { Text(t("Ouvrir la note"), color = P.accent) }
                }
                TextButton(onClick = fermer) { Text(t("Fermer"), color = P.texte) }
            }
        }
    }
}

// ------------------------------------------------------------ trash

/** « Corbeille »: restore, or delete for good (each asks first). The top bar empties it. */
@Composable
fun EcranCorbeille() {
    val notes = Depot.corbeille
    var purger by remember { mutableStateOf<Note?>(null) }
    if (notes.isEmpty()) {
        Column(Modifier.fillMaxSize().background(P.fil).padding(top = 80.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(Icones.corbeille, null, tint = P.textePale, modifier = Modifier.size(44.dp))
            Spacer(Modifier.height(12.dp))
            Text(t("La corbeille est vide."), color = P.textePale, fontSize = 15.sp)
        }
        return
    }
    val etat = rememberLazyListState()
    LazyColumn(
        Modifier.fillMaxSize().background(P.fil).ombreHaut(etat).padding(horizontal = 14.dp),
        state = etat,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item {
            Text(
                if (Langue.anglais) "${notes.size} note(s) · restore them, or delete them forever." else "${notes.size} note(s) · à restaurer, ou à supprimer pour toujours.",
                color = P.textePale, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 12.dp, bottom = 4.dp),
            )
        }
        items(notes, key = { it.id }) { n ->
            Row(Modifier.fillMaxWidth().carte(12.dp).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(n.titreAffiche.ifEmpty { t("Nouvelle note") }, color = P.texteFort, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    val apercu = Secrets.masquer(n.body, n.secretsYes).split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ").take(160)
                    if (apercu.isNotEmpty()) Text(apercu, color = P.textePale, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text((if (Langue.anglais) "deleted " else "supprimée ") + dateLongue(n.modified), color = P.textePale, fontSize = 12.sp)
                }
                Spacer(Modifier.width(10.dp))
                Bouton(t("Restaurer"), primaire = true) { Depot.restaurer(n.id) }
                Spacer(Modifier.width(4.dp))
                IconeBouton(Icones.corbeille, t("Supprimer pour toujours"), P.danger, taille = 19.dp) { purger = n }
            }
        }
        item { Spacer(Modifier.height(40.dp)) }
    }
    purger?.let { n ->
        Confirmation(
            titre = t("Supprimer pour toujours ?"),
            texte = (if (Langue.anglais) "“${n.titreAffiche}” will be deleted on every device. This can't be undone."
            else "« ${n.titreAffiche} » sera supprimée sur tous tes appareils. Impossible d'annuler."),
            action = t("Supprimer"),
            fermer = { purger = null },
        ) { Depot.purger(n.id) }
    }
}

// ------------------------------------------------------------ month scrubber

/** A month in the timeline: its header's index in the list and its note count. */
data class Repere(val index: Int, val annee: Int, val mois: Int, val nombre: Int)

/**
 * The timeline's scrubber, like Google Photos': a column of blue month lines
 * (longer when the month was busy) with the years, along the right edge. Touch or
 * drag anywhere on it: the list follows the finger, a bubble shows the month, and
 * the phone ticks at each new month.
 */
@Composable
fun GlissiereMois(etat: LazyListState, reperes: List<Repere>, total: Int, modifier: Modifier = Modifier) {
    val portee = rememberCoroutineScope()
    val vibreur = LocalHapticFeedback.current
    val densite = LocalDensity.current
    var hauteur by remember { mutableIntStateOf(1) }
    var doigt by remember { mutableStateOf<Float?>(null) }
    var dernier by remember { mutableStateOf<Repere?>(null) }
    val maxNombre = reperes.maxOf { it.nombre }.coerceAtLeast(1)
    // Fraction of the list → the month under it.
    fun repereA(f: Float): Repere {
        val cible = (f.coerceIn(0f, 1f) * (total - 1)).toInt()
        return reperes.lastOrNull { it.index <= cible } ?: reperes.first()
    }
    fun aller(y: Float) {
        val f = (y / hauteur).coerceIn(0f, 1f)
        doigt = f
        val r = repereA(f)
        if (r != dernier) {
            dernier = r
            vibreur.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
        portee.launch { etat.scrollToItem((f * (total - 1)).toInt()) }
    }
    val premier by remember { derivedStateOf { etat.firstVisibleItemIndex } }
    val position = doigt ?: (premier.toFloat() / (total - 1).coerceAtLeast(1))
    val actif = doigt != null
    val largeur by animateDpAsState(if (actif) 46.dp else 26.dp, label = "largeur")

    Box(
        modifier
            .fillMaxHeight()
            .width(largeur)
            .padding(vertical = 12.dp)
            .onSizeChanged { hauteur = it.height.coerceAtLeast(1) }
            .pointerInput(total) {
                // One gesture: the press jumps, the drag slides, the release lets go.
                awaitEachGesture {
                    val bas = awaitFirstDown()
                    bas.consume()
                    aller(bas.position.y)
                    while (true) {
                        val ev = awaitPointerEvent()
                        val p = ev.changes.firstOrNull { it.id == bas.id } ?: break
                        if (!p.pressed) break
                        p.consume()
                        aller(p.position.y)
                    }
                    doigt = null
                }
            },
    ) {
        // The month lines and the years.
        Canvas(Modifier.fillMaxSize()) {
            val w = size.width
            var annee = -1
            for (r in reperes) {
                val y = r.index.toFloat() / (total - 1) * size.height
                val l = (4.dp.toPx() + r.nombre.toFloat() / maxNombre * 14.dp.toPx()).coerceAtMost(w - 4.dp.toPx())
                val proche = actif && dernier == r
                drawLine(
                    if (proche) P.tag else P.accent.copy(alpha = if (actif) 0.9f else 0.55f),
                    Offset(w - 3.dp.toPx() - l, y), Offset(w - 3.dp.toPx(), y),
                    strokeWidth = if (proche) 3.dp.toPx() else 1.5.dp.toPx(), cap = StrokeCap.Round,
                )
                if (r.annee != annee) {
                    annee = r.annee
                    drawCircle(P.textePale, 1.8.dp.toPx(), Offset(w - 3.dp.toPx(), y))
                }
            }
        }
        // The thumb: where you are.
        val yPouce = with(densite) { (position * hauteur).toDp() }
        Box(
            Modifier
                .align(Alignment.TopEnd)
                .offset(y = yPouce - 14.dp)
                .size(width = 6.dp, height = 28.dp)
                .clip(forme(3.dp))
                .background(if (actif) P.texteFort else P.accent),
        )
    }
    // The bubble with the month, beside the finger.
    if (actif) {
        val r = dernier ?: repereA(position)
        val yBulle = with(densite) { (position * hauteur).toDp() }
        Box(Modifier.fillMaxSize()) {
            Column(
                Modifier
                    .align(Alignment.TopEnd)
                    .offset(x = (-58).dp, y = yBulle - 10.dp)
                    .ombre(12.dp, forme(18.dp), 6.dp)
                    .clip(forme(18.dp))
                    .background(P.accentPlein)
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalAlignment = Alignment.End,
            ) {
                Text(
                    (if (Langue.anglais) MONTHS[r.mois - 1] else MOIS[r.mois - 1]).replaceFirstChar { it.uppercase() },
                    color = P.surAccent, fontSize = 18.sp, fontWeight = FontWeight.Bold,
                )
                Text(
                    "${r.annee} · " + if (Langue.anglais) "${r.nombre} notes" else "${r.nombre} note" + if (r.nombre > 1) "s" else "",
                    color = P.surAccent.copy(alpha = 0.85f), fontSize = 12.sp,
                )
            }
        }
    }
}
