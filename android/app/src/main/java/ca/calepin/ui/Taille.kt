package ca.calepin.ui

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Analyse
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.t
import kotlin.math.roundToInt

/**
 * The size of the text in a note (the desktop's src/ui/zoom.rs): one to start
 * from (« Réglages »), and one of its own for each note zoomed with two fingers.
 * Both stay on this device: nothing is synced, and zooming is not editing.
 */
object TailleTexte {
    const val NORMALE = 16
    const val MIN = 12
    const val MAX = 40
    private const val CLE = "taille"
    private var prefs: SharedPreferences? = null

    var depart by mutableIntStateOf(NORMALE)
        private set

    fun charger(ctx: Context) {
        val p = ctx.applicationContext.getSharedPreferences("reglages", Context.MODE_PRIVATE)
        prefs = p
        depart = p.getInt(CLE, NORMALE).coerceIn(MIN, MAX)
    }

    fun choisirDepart(taille: Int) {
        depart = taille.coerceIn(MIN, MAX)
        prefs?.edit()?.putInt(CLE, depart)?.apply()
    }

    /** A note's size: its own, or the one from the settings. */
    fun de(noteId: String): Int = lire(Depot.m.meta(cle(noteId))) ?: depart

    /** Back at the starting size, the note follows the settings again. */
    fun garder(noteId: String, taille: Int) = Depot.m.ecrireMeta(cle(noteId), if (taille == depart) "" else taille.toString())

    fun cle(noteId: String) = "taille:$noteId"

    fun lire(v: String?): Int? = v?.toIntOrNull()?.coerceIn(MIN, MAX)

    /** The height of a line (25 at 16, the desktop's). */
    fun ligne(taille: Int): TextUnit = (taille * 25f / 16f).roundToInt().sp
}

/** Two fingers on a note: [debut] when they land, then [zoom] with how far apart they went, [fin] once they leave. */
fun Modifier.pincement(cle: Any?, debut: () -> Unit, zoom: (Float) -> Unit, fin: () -> Unit): Modifier = pointerInput(cle) {
    awaitEachGesture {
        // Before the text and the scrolling: with two fingers, neither gets them.
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        var total = 1f
        var pince = false
        while (true) {
            val ev = awaitPointerEvent(PointerEventPass.Initial)
            if (ev.changes.count { it.pressed } >= 2) {
                if (!pince) {
                    pince = true
                    debut()
                }
                total *= ev.calculateZoom()
                zoom(total)
            }
            // Until the last finger leaves: no tap nor scroll after a pinch.
            if (pince) ev.changes.forEach { it.consume() }
            if (ev.changes.none { it.pressed }) break
        }
        if (pince) fin()
    }
}

/** Tasks are drawn at the settings' size (box, text, deadline), never at a note's own zoom. */
@Composable
fun ALaTailleDeDepart(contenu: @Composable () -> Unit) {
    val d = LocalDensity.current
    val echelle = TailleTexte.depart / TailleTexte.NORMALE.toFloat()
    CompositionLocalProvider(LocalDensity provides Density(d.density * echelle, d.fontScale), content = contenu)
}

/** The settings' part: the starting size, with a sample line and a task as they will be. */
@Composable
fun ChoixTaille() {
    val taille = TailleTexte.depart
    Column(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Bouton("A−") { TailleTexte.choisirDepart(taille - 1) }
            Text("$taille", color = P.texteFort, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center, modifier = Modifier.widthIn(min = 32.dp))
            Bouton("A+") { TailleTexte.choisirDepart(taille + 1) }
            if (taille != TailleTexte.NORMALE) Bouton(t("Normale")) { TailleTexte.choisirDepart(TailleTexte.NORMALE) }
        }
        Text(
            if (Langue.anglais) "Buy bread, call Julie tomorrow." else "Acheter du pain, appeler Julie demain.",
            color = P.texte, fontSize = taille.sp, lineHeight = TailleTexte.ligne(taille),
        )
        Analyse.taches(if (Langue.anglais) "- [ ] Call Julie" else "- [ ] Appeler Julie").firstOrNull()?.let { RangeeTache(it, auBas = {}) {} }
        Text(t("Dans une note, écarte ou rapproche deux doigts : elle garde sa propre taille."), color = P.textePale, fontSize = 13.sp)
    }
}
