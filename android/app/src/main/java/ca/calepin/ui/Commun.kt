package ca.calepin.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Echeances
import ca.calepin.Langue
import ca.calepin.t
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId

// ---- Bars (Jasette's BarreHaut / barreCouleurs, dark theme)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun barreCouleurs(fond: Color = P.barre): TopAppBarColors = TopAppBarDefaults.topAppBarColors(
    containerColor = fond, scrolledContainerColor = fond,
    titleContentColor = P.texteBarre, navigationIconContentColor = P.iconeBarre, actionIconContentColor = P.iconeBarre,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BarreHaut(
    title: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    navigationIcon: @Composable () -> Unit = {},
    actions: @Composable RowScope.() -> Unit = {},
    colors: TopAppBarColors = barreCouleurs(),
) {
    TopAppBar(title = title, modifier = modifier, navigationIcon = navigationIcon, actions = actions, colors = colors)
}

/** Jasette's banner: a card with a colored dot, then its content. */
@Composable
fun Bandeau(
    couleur: Color,
    onClick: (() -> Unit)? = null,
    contenu: @Composable RowScope.() -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(top = 4.dp).carte(14.dp)
            .let { if (onClick != null) it.clickable(onClick = onClick) else it }
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(8.dp).clip(formeRonde).background(couleur))
        Spacer(Modifier.width(12.dp))
        contenu()
    }
}

/** Jasette's search field (ChampFiltre): a pill with a magnifier and a clear button. */
@Composable
fun ChampFiltre(texte: String, indication: String = t("Rechercher"), surSurface: Boolean = false, changer: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .let { if (surSurface) it.champSurface() else it.champRond() }
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icones.chercher, null, tint = P.textePale, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(8.dp))
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (texte.isEmpty()) Text(indication, color = P.textePale, fontSize = 15.sp)
            BasicTextField(
                texte, changer, singleLine = true,
                textStyle = TextStyle(color = P.texteFort, fontSize = 15.sp),
                cursorBrush = SolidColor(P.accent),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (texte.isNotEmpty()) {
            Icon(Icones.fermer, t("Effacer"), tint = P.textePale, modifier = Modifier.size(18.dp).clickable { changer("") })
        }
    }
}

/** A single-line field in the same pill (settings: code, addresses). */
@Composable
fun ChampTexte(texte: String, indication: String, modifier: Modifier = Modifier, changer: (String) -> Unit) {
    Box(modifier.champSurface().padding(horizontal = 16.dp, vertical = 12.dp), contentAlignment = Alignment.CenterStart) {
        if (texte.isEmpty()) Text(indication, color = P.textePale, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        BasicTextField(
            texte, changer, singleLine = true,
            textStyle = TextStyle(color = P.texteFort, fontSize = 15.sp),
            cursorBrush = SolidColor(P.accent),
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/**
 * The desktop's segmented switch (Notes | Échéances, Note | Tâches): a
 * surface with 3 dp of padding, each segment rounded 8, the chosen one lighter.
 */
@Composable
fun Segments(modifier: Modifier = Modifier, contenu: @Composable RowScope.() -> Unit) {
    Row(
        modifier.fillMaxWidth().clip(forme(10.dp)).background(P.surface).padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        content = contenu,
    )
}

@Composable
fun RowScope.Segment(icone: ImageVector, libelle: String, choisi: Boolean, badge: Int = 0, onClick: () -> Unit) {
    Row(
        Modifier.weight(1f).clip(forme(8.dp)).background(if (choisi) P.choisi else P.liste)
            .clickable(onClick = onClick).padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icone, null, tint = if (choisi) P.texteFort else P.icone, modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(6.dp))
        Text(libelle, color = if (choisi) P.texteFort else P.texte, fontSize = 14.sp, maxLines = 1)
        if (badge > 0) {
            Spacer(Modifier.width(6.dp))
            Text(
                badge.toString(), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                modifier = Modifier.clip(formePilule).background(P.danger).padding(horizontal = 6.dp),
            )
        }
    }
}

/** The desktop's small button: accent (primary) or gray, rounded 8. */
@Composable
fun Bouton(libelle: String, primaire: Boolean = false, couleurTexte: Color = if (!primaire) P.texteFort else if (P.ega) Color.Black else P.surAccent, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Text(
        libelle, color = couleurTexte, fontSize = 14.sp, maxLines = 1,
        modifier = modifier.clip(forme(8.dp)).background(if (primaire) P.accent else P.choisi)
            .clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 8.dp),
    )
}

/**
 * Jasette's deadline chip (Continuite.kt, PuceEcheance): accent, a softer
 * red once past, the names' chip measures. The text is the desktop's
 * `due_label` (« 📅 demain 17 h »).
 */
@Composable
fun PuceEcheance(due: String, taille: TextUnit = 13.sp) {
    val texte = Echeances.libelle(due, LocalDate.now(), Langue.anglais) ?: return
    val passee = Echeances.enRetard(due, LocalDateTime.now())
    val couleur = if (passee) Color(0xFFF87171) else P.accent
    val rond = taille.value * 1.15f
    Text(
        texte, color = couleur, fontSize = (taille.value * 0.95f).sp, fontWeight = FontWeight.SemiBold,
        lineHeight = rond.sp, maxLines = 1,
        style = TextStyle(
            platformStyle = PlatformTextStyle(includeFontPadding = false),
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.Both),
        ),
        modifier = Modifier
            .padding(1.dp)
            .background(couleur.copy(alpha = 0.12f), formePilule)
            .border(1.dp, couleur.copy(alpha = 0.35f), formePilule)
            .padding(horizontal = 8.dp, vertical = 2.dp),
    )
}

/** A section title in capitals (the desktop's `section_title`). */
@Composable
fun TitreSection(texte: String, couleur: Color = P.textePale, modifier: Modifier = Modifier) {
    Text(
        texte.uppercase(), color = couleur, fontSize = 11.sp, fontWeight = FontWeight.Bold,
        modifier = modifier.padding(start = 10.dp, top = 12.dp, bottom = 4.dp),
    )
}

@Composable
fun IconeBouton(icone: ImageVector, description: String?, teinte: Color = P.icone, taille: Dp = 22.dp, onClick: () -> Unit) {
    Box(
        Modifier.size(44.dp).clip(formeRonde).clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Icon(icone, description, tint = teinte, modifier = Modifier.size(taille)) }
}

// ---- Dates (the desktop's short_date, day_label, month_label)

internal val MOIS = listOf("janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre")
internal val MONTHS = listOf("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December")
private val JOURS = listOf("lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche")
private val DAYS = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")

fun local(ms: Long): LocalDateTime = LocalDateTime.ofInstant(Instant.ofEpochMilli(ms), ZoneId.systemDefault())

/** The list's date: the time today, otherwise « 11 déce » / « Dec 11 ». */
fun dateCourte(ms: Long): String {
    val d = local(ms)
    return if (d.toLocalDate() == LocalDate.now()) "%02d:%02d".format(d.hour, d.minute)
    else if (Langue.anglais) "${MONTHS[d.monthValue - 1].take(3)} ${d.dayOfMonth}"
    else "${d.dayOfMonth} ${MOIS[d.monthValue - 1].take(4)}"
}

fun dateLongue(ms: Long): String {
    val d = local(ms)
    return "%04d-%02d-%02d %02d:%02d".format(d.year, d.monthValue, d.dayOfMonth, d.hour, d.minute)
}

fun heure(ms: Long): String = local(ms).let { "%02d:%02d".format(it.hour, it.minute) }

fun moisLibelle(annee: Int, mois: Int): String =
    if (Langue.anglais) "${MONTHS[mois - 1]} $annee" else "${MOIS[mois - 1]} $annee"

fun jourLibelle(d: LocalDate): String {
    val auj = LocalDate.now()
    if (d == auj) return t("Aujourd'hui")
    if (d == auj.minusDays(1)) return t("Hier")
    val wd = d.dayOfWeek.value - 1
    return if (Langue.anglais) "${DAYS[wd]}, ${MONTHS[d.monthValue - 1]} ${d.dayOfMonth}"
    else "${JOURS[wd]} ${d.dayOfMonth} ${MOIS[d.monthValue - 1]}"
}

/** 12 345 (narrow no-break space in French, comma in English). */
fun entier(n: Int): String {
    val s = n.toString()
    val sep = if (Langue.anglais) ',' else ' '
    val sb = StringBuilder()
    s.forEachIndexed { i, ch ->
        if (i > 0 && (s.length - i) % 3 == 0) sb.append(sep)
        sb.append(ch)
    }
    return sb.toString()
}
