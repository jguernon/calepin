package ca.calepin.ui

import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Shapes
import androidx.compose.material3.TextFieldColors
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// ---- Jasette's « Sombre » (dark) theme: the exact values of Jasette's
// Android Theme.kt (`sombre()`), which are the desktop's Palette::sombre().
// Only the dark theme: no Glass, EGA, Live or Sirène here.

/** An opaque 0xRRGGBB color. */
fun couleur(hex: Long) = Color(0xFF000000 or hex)
private fun c(hex: Long) = couleur(hex)

/**
 * The palette under Jasette's names (`P.fond`, `P.accent`…).
 * `expediteur` (#f08a6c, a group's sender name in Jasette) is the hashtag color.
 */
object P {
    val fond = c(0x1c1c1e)
    val ecran = c(0x1c1c1e)
    val barre = c(0x1c1c1e)
    val liste = c(0x252527)
    val fil = c(0x000000)
    val surface = c(0x2c2c2e)
    val bordCarte = Color.Transparent
    val filet = c(0x1c1c1e)
    val champ = c(0x333336)
    val choisi = c(0x3a3a3c)
    val survol = c(0x2e2e30)
    val traitFin = c(0x333335)
    val menu = c(0x2c2c2e)
    val carte = c(0x1c1c1e)
    val texteFort = c(0xffffff)
    val texte = c(0xc7c7cc)
    val textePale = c(0x8e8e93)
    val apercu = c(0xa0a0a5)
    val icone = c(0xa0a0a5)
    val accent = c(0x2f6bff)
    val accentPlein = c(0x2f6bff)
    val surAccent = Color.White
    val titre = c(0xffffff)
    val expediteur = c(0xf08a6c)
    /** Hashtags: Jasette's group sender color, as on the desktop. */
    val tag = expediteur
    val jourFond = c(0x2c2c2e)
    val interrupteurEteint = c(0x48484a)
    val trouve = c(0xffd60a)
    val danger = c(0xff453a)
    val succes = c(0x30d158)
    val averti = c(0xd97706)
    val texteBarre = titre
    val iconeBarre = icone
    val accentBarre = accent
    val selection = choisi
}

// ---- Shapes (Jasette's, without the square EGA corners)

fun forme(r: Dp): Shape = RoundedCornerShape(r)
val formeRonde: Shape = CircleShape
val formePilule: Shape = RoundedCornerShape(50)
val formeBouton: Shape = CircleShape

/** A card (the desktop's `verre()`): a flat fill, corners of radius [r]. */
fun Modifier.carte(r: Dp, fond: Color = P.surface, bord: Color = P.bordCarte): Modifier {
    val f = forme(r)
    return clip(f).background(fond).let { if (bord.alpha > 0f) it.border(1.dp, bord, f) else it }
}

/** The common height and radius of input fields: a pill of 44 dp. */
val HAUT_CHAMP = 44.dp
val RAYON_CHAMP = HAUT_CHAMP / 2
val formeChamp: Shape get() = forme(RAYON_CHAMP)

fun Modifier.champRond(): Modifier = heightIn(min = HAUT_CHAMP).carte(RAYON_CHAMP)

/** A field on a raised surface (card, dialog): lighter, with a border (Jasette's dark values). */
val fondChampSurface = c(0x3a3a3c)
val bordChampSurface = c(0x4a4a4e)
fun Modifier.champSurface(): Modifier = heightIn(min = HAUT_CHAMP).carte(RAYON_CHAMP, fondChampSurface, bordChampSurface)

@Composable
fun couleursChamp(): TextFieldColors = OutlinedTextFieldDefaults.colors(
    focusedBorderColor = P.accent, cursorColor = P.accent, unfocusedBorderColor = bordChampSurface,
    focusedContainerColor = fondChampSurface, unfocusedContainerColor = fondChampSurface,
)

/** A floating bar or menu: soft shadow, opaque menu color. */
fun Modifier.flottant(r: Dp): Modifier {
    val f = forme(r)
    return shadow(8.dp, f).clip(f).background(P.menu)
}

/** Transparent system bars with light icons: the app draws underneath. */
@Composable
private fun BarresSysteme() {
    val activite = LocalContext.current as? ComponentActivity ?: return
    DisposableEffect(Unit) {
        val transparent = android.graphics.Color.TRANSPARENT
        val style = SystemBarStyle.dark(transparent)
        activite.enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
        if (android.os.Build.VERSION.SDK_INT >= 29) activite.window.isNavigationBarContrastEnforced = false
        onDispose {}
    }
}

@Composable
fun CalepinTheme(contenu: @Composable () -> Unit) {
    BarresSysteme()
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = P.accent, onPrimary = Color.White, secondary = P.expediteur,
            background = P.fond, onBackground = P.texteFort, surface = P.fond, onSurface = P.texteFort,
            surfaceVariant = P.surface, onSurfaceVariant = P.texte,
            surfaceContainer = P.menu, surfaceContainerHigh = P.menu, surfaceContainerHighest = P.champ,
            outline = P.traitFin, outlineVariant = P.traitFin, error = P.danger,
        ),
        typography = Typography(),
        shapes = Shapes(),
        content = contenu,
    )
}
