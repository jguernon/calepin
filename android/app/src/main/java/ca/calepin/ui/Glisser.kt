package ca.calepin.ui

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Analyse
import ca.calepin.Langue
import ca.calepin.t
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * How tasks are checked (the desktop's src/ui/swipe.rs): a box, or sliding
 * the row, one way to mark it done, the other way to send it to the bottom of
 * its list. Kept on this device.
 */
object GesteTaches {
    private const val STYLE = "taches_style"
    private const val SENS = "taches_sens"
    private var prefs: SharedPreferences? = null

    var glisser by mutableStateOf(false)
        private set
    /** « Fait » is to the left (else to the right). */
    var faitAGauche by mutableStateOf(false)
        private set

    fun charger(ctx: Context) {
        val p = ctx.applicationContext.getSharedPreferences("reglages", Context.MODE_PRIVATE)
        prefs = p
        glisser = p.getString(STYLE, null) == "glisser"
        faitAGauche = p.getString(SENS, null) == "gauche"
    }

    fun choisirStyle(g: Boolean) {
        glisser = g
        prefs?.edit()?.putString(STYLE, if (g) "glisser" else "case")?.apply()
    }

    fun choisirSens(gauche: Boolean) {
        faitAGauche = gauche
        prefs?.edit()?.putString(SENS, if (gauche) "gauche" else "droite")?.apply()
    }

    /** Sliding by [dx] means « done » (else « to the bottom »). */
    fun estFait(dx: Float) = (dx < 0f) == faitAGauche
}

/** At the left of a task: its box or, for tasks that slide, a dot, then a check. */
@Composable
fun MarqueTache(faite: Boolean, modifier: Modifier = Modifier, taille: Dp = 19.dp) {
    if (GesteTaches.glisser && !faite) {
        Box(modifier.size(taille), contentAlignment = Alignment.Center) {
            Box(Modifier.size(7.dp).clip(formeRonde).background(P.icone))
        }
        return
    }
    val icone = if (GesteTaches.glisser) Icones.coche else if (faite) Icones.caseCochee else Icones.caseVide
    Icon(icone, null, tint = if (faite) P.succes else P.icone, modifier = modifier.size(taille))
}

/** Let go past this, the slide counts. */
private val COMPTE = 80.dp
private val MAXIMUM = 140.dp

/**
 * A task row that slides when the settings say so. [auBas] null: its list has
 * no bottom to go to (sorted by date), that side doesn't move.
 */
@Composable
fun TacheGlissante(faite: Boolean, basculer: () -> Unit, auBas: (() -> Unit)?, contenu: @Composable () -> Unit) {
    if (!GesteTaches.glisser) {
        contenu()
        return
    }
    val portee = rememberCoroutineScope()
    val dx = remember { Animatable(0f) }
    val faireBasculer by rememberUpdatedState(basculer)
    val faireAuBas by rememberUpdatedState(auBas)
    val vibration = LocalHapticFeedback.current
    Box(
        Modifier.clip(forme(8.dp)).pointerInput(Unit) {
            val compte = COMPTE.toPx()
            val maximum = MAXIMUM.toPx()
            // The finger's own position: the row may stay behind it.
            var doigt = 0f
            fun suivi() = if (!GesteTaches.estFait(doigt) && faireAuBas == null) 0f else doigt.coerceIn(-maximum, maximum)
            detectHorizontalDragGestures(
                onDragStart = { doigt = 0f },
                onDragCancel = { portee.launch { dx.animateTo(0f) } },
                onDragEnd = {
                    val fin = suivi()
                    portee.launch { dx.animateTo(0f) }
                    if (abs(fin) >= compte) if (GesteTaches.estFait(fin)) faireBasculer() else faireAuBas?.invoke()
                },
            ) { changement, pas ->
                changement.consume()
                val avant = abs(suivi()) >= compte
                doigt += pas
                val x = suivi()
                if (!avant && abs(x) >= compte) vibration.performHapticFeedback(HapticFeedbackType.LongPress)
                portee.launch { dx.snapTo(x) }
            }
        },
    ) {
        val x = dx.value
        if (x != 0f) Dessous(x, faite, Modifier.matchParentSize())
        Box(
            Modifier.offset { IntOffset(x.roundToInt(), 0) }
                .let { if (x != 0f) it.clip(forme(8.dp)).background(if (P.ega) P.survol else P.surface) else it },
        ) { contenu() }
    }
}

/** What shows where the row was: full color once letting go counts. */
@Composable
private fun Dessous(x: Float, faite: Boolean, modifier: Modifier) {
    val compte = with(androidx.compose.ui.platform.LocalDensity.current) { abs(x) >= COMPTE.toPx() }
    val (icone, nom, couleur) = when {
        !GesteTaches.estFait(x) -> Triple(Icones.auBas, t("Au bas"), P.accent)
        faite -> Triple(Icones.restaurer, t("À faire"), P.averti)
        else -> Triple(Icones.coche, t("Fait"), P.succes)
    }
    val texte = if (!compte) couleur else if (P.ega) Color.Black else Color.White
    Row(
        modifier.background(if (compte) couleur else couleur.copy(alpha = 0.18f), forme(8.dp)).padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp, if (x < 0f) Alignment.End else Alignment.Start),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icone, null, tint = texte, modifier = Modifier.size(17.dp))
        Text(nom, color = texte, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** The settings' part: box or slide, which way, and tasks to try it on. */
@Composable
fun ChoixGesteTaches() {
    val trait = @Composable { HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin) }
    val g = GesteTaches.glisser
    ChoixRangee(Icones.caseCochee, t("Case à cocher"), t("Toucher la tâche pour la cocher"), !g) { GesteTaches.choisirStyle(false) }
    trait()
    ChoixRangee(Icones.glisser, t("Glisser la tâche"), t("D'un côté : faite. De l'autre : au bas de sa liste"), g) { GesteTaches.choisirStyle(true) }
    if (g) {
        val gauche = GesteTaches.faitAGauche
        trait()
        ChoixRangee(Icones.versDroite, t("Fait à droite"), t("Au bas à gauche"), !gauche) { GesteTaches.choisirSens(false) }
        trait()
        ChoixRangee(Icones.versGauche, t("Fait à gauche"), t("Au bas à droite"), gauche) { GesteTaches.choisirSens(true) }
    }
    trait()
    var essai by remember(Langue.anglais) {
        mutableStateOf(if (Langue.anglais) "- [ ] Call Julie\n- [ ] Buy bread\n- [ ] Water the plants" else "- [ ] Appeler Julie\n- [ ] Acheter du pain\n- [ ] Arroser les plantes")
    }
    Column(Modifier.padding(horizontal = 8.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(t("Essaie ici :"), color = P.textePale, fontSize = 13.sp, modifier = Modifier.padding(start = 8.dp, bottom = 2.dp))
        for (tache in Analyse.taches(essai)) {
            key(tache.texte, tache.ligne) {
                RangeeTache(tache, auBas = { essai = Analyse.tacheAuBas(essai, tache.ligne) }) { essai = Analyse.basculer(essai, tache.ligne) }
            }
        }
    }
}
