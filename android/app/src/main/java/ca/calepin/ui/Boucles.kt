package ca.calepin.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Analyse
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.t
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** One open loop, with its note and maybe a later note that answers it (the desktop's `LoopItem`). */
data class ElementBoucle(val note: Note, val boucle: Analyse.Boucle, val reponse: Note?)

/** The open loops of the notes (the desktop's `loops::collect`). */
object Boucles {
    /** « Récentes »: loops in notes changed in the last 45 days. */
    private const val JOURS = 45L

    private fun limite() = System.currentTimeMillis() - JOURS * 86_400_000L

    fun toutes(notes: List<Note>): List<ElementBoucle> {
        val recent = limite()
        return notes.flatMap { n ->
            Analyse.boucles(n.body).map { b ->
                val rep = if (n.modified < recent) null else notes.firstOrNull { o ->
                    o.id != n.id && o.modified > n.created && o.modified >= recent && Analyse.repondABoucle(b, o.title + "\n" + o.body)
                }
                ElementBoucle(n, b, rep)
            }
        }.sortedWith(compareByDescending<ElementBoucle> { it.note.modified }.thenBy { it.boucle.ligne })
    }

    fun recentes(notes: List<Note>): List<ElementBoucle> {
        val recent = limite()
        return notes.flatMap { n -> if (n.modified < recent) emptyList() else Analyse.boucles(n.body).map { ElementBoucle(n, it, null) } }
    }

    fun estRecente(e: ElementBoucle) = e.note.modified >= limite()
}

private val formatDate = DateTimeFormatter.ofPattern("yyyy-MM-dd")

/** « Boucles ouvertes »: what the notes promise, await or ask, not settled yet. */
@Composable
fun EcranBoucles() {
    var toutes by rememberSaveable { mutableStateOf(false) }
    val elements = remember(Depot.notes) { Boucles.toutes(Depot.notes) }
    val montres = if (toutes) elements else elements.filter { Boucles.estRecente(it) }
    val etat = rememberLazyListState()
    Column(Modifier.fillMaxSize().background(P.fil).padding(start = 14.dp, end = 14.dp, top = 14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((v, nom) in listOf(false to t("Récentes"), true to t("Toutes"))) {
                Text(
                    nom, color = if (toutes == v) P.texteFort else P.texte, fontSize = 14.sp,
                    modifier = Modifier.clip(forme(8.dp)).background(if (toutes == v) P.choisi else P.surface)
                        .clickable { toutes = v }.padding(horizontal = 14.dp, vertical = 7.dp),
                )
            }
        }
        Text(
            t("Ce que tes notes promettent, attendent ou demandent, pas encore réglé. « Réglé » ajoute ✓ au bout de la ligne."),
            color = P.textePale, fontSize = 13.sp,
        )
        LazyColumn(Modifier.weight(1f).fillMaxWidth().ombreHaut(etat), state = etat, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (montres.isEmpty()) {
                item {
                    Text(
                        if (toutes) t("Aucune boucle ouverte. Tout est réglé!") else t("Aucune boucle ouverte ces 45 derniers jours."),
                        color = P.textePale, fontSize = 15.sp, modifier = Modifier.padding(8.dp),
                    )
                }
            }
            itemsIndexed(montres, key = { _, e -> e.note.id + ":" + e.boucle.ligne }) { _, e -> RangeeBoucle(e) }
            item { Spacer(Modifier.height(170.dp)) }
        }
    }
}

@Composable
private fun RangeeBoucle(e: ElementBoucle) {
    val (ic, genre) = when (e.boucle.genre) {
        Analyse.Genre.PROMESSE -> Icones.promesse to t("Promis")
        Analyse.Genre.ATTENTE -> Icones.sablier to t("En attente")
        Analyse.Genre.QUESTION -> Icones.question to t("Question")
    }
    val date = Instant.ofEpochMilli(e.note.modified).atZone(ZoneId.systemDefault()).format(formatDate)
    val meta = listOfNotNull(genre, e.boucle.personne, e.note.titreAffiche.ifEmpty { t("Nouvelle note") }, date).joinToString(" · ")
    Row(
        Modifier.fillMaxWidth().clip(forme(12.dp)).background(P.surface).clickable { Depot.ouvrir(e.note.id) }
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Icon(ic, null, tint = P.tag, modifier = Modifier.padding(top = 2.dp).size(17.dp))
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(e.boucle.texte, color = P.texteFort, fontSize = 15.sp, lineHeight = 21.sp)
            Text(meta, color = P.textePale, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            e.reponse?.let { r ->
                val titre = r.titreAffiche.ifEmpty { t("Nouvelle note") }
                Text(
                    if (Langue.anglais) "Maybe settled in “$titre”" else "Peut-être réglé dans « $titre »",
                    color = P.accent, fontSize = 13.sp, modifier = Modifier.padding(top = 2.dp).clickable { Depot.ouvrir(r.id) },
                )
                Bouton(t("Oui, fermer"), primaire = true) { Depot.fermerBoucle(e.note.id, e.boucle.ligne) }
            }
        }
        Spacer(Modifier.width(8.dp))
        Row(
            Modifier.clip(forme(8.dp)).background(P.fil).clickable { Depot.fermerBoucle(e.note.id, e.boucle.ligne) }
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icones.coche, null, tint = P.succes, modifier = Modifier.size(14.dp))
            Spacer(Modifier.width(4.dp))
            Text(t("Réglé"), color = P.texte, fontSize = 13.sp)
        }
    }
}
