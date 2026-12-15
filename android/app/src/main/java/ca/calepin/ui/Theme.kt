package ca.calepin.ui

import android.content.Context
import android.content.SharedPreferences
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
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import ca.calepin.R

// ---- Jasette's themes, as on the desktop (src/ui/theme.rs):
// « Sombre » (dark, the default): the exact values of Jasette's Android `sombre()`;
// « Clair » (light): Jasette's glass colors (lavender), laid flat on its background;
// « EGA »: Jasette's `egaPalette()`: black, 16 EGA colors, square corners, hard shadows.

/** The themes, kept in the "theme" setting by their id. */
enum class Theme(val id: String) {
    SOMBRE("sombre"),
    CLAIR("clair"),
    /** The 16-color screen of an 80s PC: EGA palette, IBM VGA 8x16 font, square corners. */
    EGA("ega");

    companion object {
        /** The theme for a settings id; dark by default. */
        fun depuis(id: String?) = entries.firstOrNull { it.id == id } ?: SOMBRE
    }
}

/** An opaque 0xRRGGBB color. */
fun couleur(hex: Long) = Color(0xFF000000 or hex)
private fun c(hex: Long) = couleur(hex)

// The exact EGA palette (IBM EGA adapter, like ega-theme.css and Jasette).
const val EGA_NOIR = 0x000000L
const val EGA_BLEU = 0x0000aaL
const val EGA_GRIS_CLAIR = 0xaaaaaaL
const val EGA_GRIS = 0x555555L
const val EGA_CYAN_VIF = 0x55ffffL
const val EGA_VERT_VIF = 0x55ff55L
const val EGA_ROUGE_VIF = 0xff5555L
const val EGA_JAUNE = 0xffff55L
const val EGA_BLANC = 0xffffffL

/**
 * A theme's colors, under Jasette's names (`P.fond`, `P.accent`…).
 * `tag` (Jasette's group sender color) is the hashtag color.
 */
class Palette(
    val theme: Theme,
    val fond: Color,
    val ecran: Color,
    val barre: Color,
    val liste: Color,
    val fil: Color,
    val surface: Color,
    /** The border of cards and groups (transparent in dark and light, gray in EGA). */
    val bordCarte: Color,
    val filet: Color,
    val champ: Color,
    val choisi: Color,
    val survol: Color,
    val traitFin: Color,
    val menu: Color,
    val carte: Color,
    val texteFort: Color,
    val texte: Color,
    val textePale: Color,
    val apercu: Color,
    val icone: Color,
    val accent: Color,
    /** The flat accent under [surAccent] text (buttons, badges): EGA blue in EGA. */
    val accentPlein: Color,
    val surAccent: Color,
    val titre: Color,
    val expediteur: Color,
    val jourFond: Color,
    val interrupteurEteint: Color,
    val trouve: Color,
    val danger: Color,
    val succes: Color,
    val averti: Color,
    /** A field on a raised surface (card, dialog) and its border. */
    val champSurface: Color,
    val bordChampSurface: Color,
) {
    val tag get() = expediteur
    val texteBarre get() = titre
    val iconeBarre get() = icone
    val accentBarre get() = accent
    val selection get() = choisi
    val ega get() = theme == Theme.EGA
    val clair get() = theme == Theme.CLAIR
    /** Square corners: EGA. */
    val carre get() = ega
}

private fun sombre() = Palette(
    theme = Theme.SOMBRE,
    fond = c(0x1c1c1e), ecran = c(0x1c1c1e), barre = c(0x1c1c1e), liste = c(0x252527), fil = c(0x000000),
    surface = c(0x2c2c2e), bordCarte = Color.Transparent, filet = c(0x1c1c1e),
    champ = c(0x333336), choisi = c(0x3a3a3c), survol = c(0x2e2e30), traitFin = c(0x333335),
    menu = c(0x2c2c2e), carte = c(0x1c1c1e),
    texteFort = c(0xffffff), texte = c(0xc7c7cc), textePale = c(0x8e8e93), apercu = c(0xa0a0a5), icone = c(0xa0a0a5),
    accent = c(0x2f6bff), accentPlein = c(0x2f6bff), surAccent = Color.White, titre = c(0xffffff),
    expediteur = c(0xf08a6c), jourFond = c(0x2c2c2e),
    interrupteurEteint = c(0x48484a), trouve = c(0xffd60a),
    danger = c(0xff453a), succes = c(0x30d158), averti = c(0xd97706),
    champSurface = c(0x3a3a3c), bordChampSurface = c(0x4a4a4e),
)

/**
 * Jasette's glass (lavender tint), flattened: its translucent whites laid on its
 * background #ebe9f5 (Calepin's screens are opaque), the thread white; its text,
 * accent, sender, danger and success colors as is.
 */
private fun clair() = Palette(
    theme = Theme.CLAIR,
    fond = c(0xebe9f5), ecran = c(0xebe9f5), barre = c(0xebe9f5), liste = c(0xf5f4fa), fil = c(0xffffff),
    surface = c(0xf2f1f8), bordCarte = Color.Transparent, filet = c(0xebe9f5),
    champ = c(0xe4e2ee), choisi = c(0xdcd9ec), survol = c(0xe6e4f1), traitFin = c(0xdddbe8),
    menu = c(0xffffff), carte = c(0xffffff),
    texteFort = c(0x262628), texte = c(0x6a6a72), textePale = c(0x9a9a9d), apercu = c(0x6a6a72), icone = c(0x6a6a72),
    accent = c(0x3b82f6), accentPlein = c(0x3b82f6), surAccent = Color.White, titre = c(0x262628),
    expediteur = c(0x8b5cf6), jourFond = c(0xf5f4fa),
    interrupteurEteint = c(0x9a9a9d).copy(alpha = 0.35f), trouve = c(0xfbbf24),
    danger = c(0xdc2626), succes = c(0x16a34a), averti = c(0xd97706),
    champSurface = c(0xebe9f5), bordChampSurface = Color.Black.copy(alpha = 0.12f),
)

/**
 * Claude Desktop's EGA (ega-theme.css), as Jasette's `egaPalette()`: everything on
 * black, light gray text, titles and hashtags in yellow, selection white on blue,
 * gray lines (#555555), bright cyan accent, blue fills.
 */
private fun ega() = Palette(
    theme = Theme.EGA,
    fond = c(EGA_NOIR), ecran = c(EGA_NOIR), barre = c(EGA_NOIR), liste = c(EGA_NOIR), fil = c(EGA_NOIR),
    surface = c(EGA_NOIR), bordCarte = c(EGA_GRIS), filet = c(EGA_GRIS),
    champ = c(EGA_NOIR), choisi = c(EGA_BLEU), survol = c(EGA_GRIS), traitFin = c(EGA_GRIS),
    menu = c(EGA_NOIR), carte = c(EGA_NOIR),
    texteFort = c(EGA_BLANC), texte = c(EGA_GRIS_CLAIR), textePale = c(EGA_GRIS_CLAIR),
    apercu = c(EGA_GRIS_CLAIR), icone = c(EGA_GRIS_CLAIR),
    accent = c(EGA_CYAN_VIF), accentPlein = c(EGA_BLEU), surAccent = c(EGA_BLANC), titre = c(EGA_JAUNE),
    expediteur = c(EGA_JAUNE), jourFond = c(EGA_NOIR),
    interrupteurEteint = c(EGA_GRIS), trouve = c(EGA_JAUNE),
    danger = c(EGA_ROUGE_VIF), succes = c(EGA_VERT_VIF), averti = c(0xaa5500),
    champSurface = c(EGA_NOIR), bordChampSurface = c(EGA_GRIS),
)

/** The chosen theme: Compose state, kept in SharedPreferences (like the language). */
object Apparence {
    private const val PREFS = "reglages"
    private const val CLE = "theme"
    private var prefs: SharedPreferences? = null

    var theme by mutableStateOf(Theme.SOMBRE)
        private set

    private val SOMBRE = sombre()
    private val CLAIR = clair()
    private val EGA = ega()

    /** The current theme's palette (reading it subscribes the caller). */
    val palette: Palette get() = when (theme) {
        Theme.SOMBRE -> SOMBRE
        Theme.CLAIR -> CLAIR
        Theme.EGA -> EGA
    }

    fun charger(ctx: Context) {
        val p = ctx.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        prefs = p
        theme = Theme.depuis(p.getString(CLE, null))
    }

    fun choisir(t: Theme) {
        theme = t
        prefs?.edit()?.putString(CLE, t.id)?.apply()
        ca.calepin.Widgets.rafraichir()
    }
}

/**
 * The current theme's palette under the usual names (`P.fond`, `P.accent`…):
 * each read goes through [Apparence]'s state, so changing theme redraws everything.
 */
object P {
    private val p get() = Apparence.palette
    val ega get() = p.ega
    val clair get() = p.clair
    val carre get() = p.carre
    val fond get() = p.fond
    val ecran get() = p.ecran
    val barre get() = p.barre
    val liste get() = p.liste
    val fil get() = p.fil
    val surface get() = p.surface
    val bordCarte get() = p.bordCarte
    val filet get() = p.filet
    val champ get() = p.champ
    val choisi get() = p.choisi
    val survol get() = p.survol
    val traitFin get() = p.traitFin
    val menu get() = p.menu
    val carte get() = p.carte
    val texteFort get() = p.texteFort
    val texte get() = p.texte
    val textePale get() = p.textePale
    val apercu get() = p.apercu
    val icone get() = p.icone
    val accent get() = p.accent
    val accentPlein get() = p.accentPlein
    val surAccent get() = p.surAccent
    val titre get() = p.titre
    val expediteur get() = p.expediteur
    /** Hashtags: Jasette's group sender color, as on the desktop. */
    val tag get() = p.tag
    val jourFond get() = p.jourFond
    val interrupteurEteint get() = p.interrupteurEteint
    val trouve get() = p.trouve
    val danger get() = p.danger
    val succes get() = p.succes
    val averti get() = p.averti
    val texteBarre get() = p.texteBarre
    val iconeBarre get() = p.iconeBarre
    val accentBarre get() = p.accentBarre
    val selection get() = p.selection
    /** The text font: the system's, or IBM VGA 8x16 in EGA (as Jasette). */
    val police: FontFamily get() = if (p.ega) POLICE_IBM else FontFamily.Default
}

/** The IBM VGA 8x16 font (PxPlus, from "The Ultimate Oldschool PC Font Pack", CC BY-SA 4.0). */
private val POLICE_IBM = FontFamily(Font(R.font.pxplus_ibm_vga_8x16))

// ---- Shapes: the desktop's `radius()`, square corners in EGA ----

/** A corner's radius: the one requested, or a square corner in EGA. */
fun rayon(r: Dp): Dp = if (P.carre) 0.dp else r

/** A rounded rectangle of radius [r] (square in EGA). */
fun forme(r: Dp): Shape = if (P.carre) RectangleShape else RoundedCornerShape(r)
/** A circle (badge, dot): square in EGA. */
val formeRonde: Shape get() = if (P.carre) RectangleShape else CircleShape
/** A pill: square in EGA. */
val formePilule: Shape get() = if (P.carre) RectangleShape else RoundedCornerShape(50)
/** The shape of Material buttons (pill, or square in EGA). */
val formeBouton: Shape get() = if (P.carre) RectangleShape else CircleShape

/** A card (the desktop's `verre()`): a flat fill, its border (gray in EGA), corners of radius [r]. */
fun Modifier.carte(r: Dp, fond: Color = P.surface, bord: Color = P.bordCarte): Modifier {
    val f = forme(r)
    return clip(f).background(fond).let { if (bord.alpha > 0f) it.border(1.dp, bord, f) else it }
}

/** The common height and radius of input fields: a pill of 44 dp (square in EGA). */
val HAUT_CHAMP = 44.dp
val RAYON_CHAMP = HAUT_CHAMP / 2
val formeChamp: Shape get() = forme(RAYON_CHAMP)

fun Modifier.champRond(): Modifier = heightIn(min = HAUT_CHAMP).carte(RAYON_CHAMP)

/** A field on a raised surface (card, dialog): set apart by its tone and a border. */
val fondChampSurface: Color get() = Apparence.palette.champSurface
val bordChampSurface: Color get() = Apparence.palette.bordChampSurface
fun Modifier.champSurface(): Modifier = heightIn(min = HAUT_CHAMP).carte(RAYON_CHAMP, fondChampSurface, bordChampSurface)

@Composable
fun couleursChamp(): TextFieldColors = OutlinedTextFieldDefaults.colors(
    focusedBorderColor = P.accent, cursorColor = if (P.ega) c(EGA_JAUNE) else P.accent, unfocusedBorderColor = bordChampSurface,
    focusedContainerColor = fondChampSurface, unfocusedContainerColor = fondChampSurface,
)

/** A floating bar or menu: soft shadow, or a framed EGA window with a hard drop shadow. */
fun Modifier.flottant(r: Dp): Modifier {
    val f = forme(r)
    return if (P.ega) {
        drawBehind { drawRect(c(EGA_GRIS), topLeft = Offset(3.dp.toPx(), 3.dp.toPx()), size = size) }
            .background(c(EGA_NOIR)).border(1.dp, c(EGA_GRIS_CLAIR), f)
    } else {
        shadow(8.dp, f).clip(f).background(P.menu)
    }
}

/** A soft shadow, or in EGA the hard gray drop shadow (offset [decalage]). */
fun Modifier.ombre(elevation: Dp, f: Shape, decalage: Dp = 3.dp): Modifier =
    if (P.ega) drawBehind { drawRect(c(EGA_GRIS), topLeft = Offset(decalage.toPx(), decalage.toPx()), size = size) }
    else shadow(elevation, f)

/** Transparent system bars: light icons, dark ones in the light theme. */
@Composable
private fun BarresSysteme() {
    val activite = LocalContext.current as? ComponentActivity ?: return
    val clair = P.clair
    DisposableEffect(clair) {
        val transparent = android.graphics.Color.TRANSPARENT
        val style = if (clair) SystemBarStyle.light(transparent, transparent) else SystemBarStyle.dark(transparent)
        activite.enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
        if (android.os.Build.VERSION.SDK_INT >= 29) activite.window.isNavigationBarContrastEnforced = false
        onDispose {}
    }
}

/** Material typography, all in the IBM font for EGA. */
private val TYPO_EGA: Typography by lazy {
    val base = Typography()
    fun TextStyle.ibm() = copy(fontFamily = POLICE_IBM)
    Typography(
        displayLarge = base.displayLarge.ibm(), displayMedium = base.displayMedium.ibm(), displaySmall = base.displaySmall.ibm(),
        headlineLarge = base.headlineLarge.ibm(), headlineMedium = base.headlineMedium.ibm(), headlineSmall = base.headlineSmall.ibm(),
        titleLarge = base.titleLarge.ibm(), titleMedium = base.titleMedium.ibm(), titleSmall = base.titleSmall.ibm(),
        bodyLarge = base.bodyLarge.ibm(), bodyMedium = base.bodyMedium.ibm(), bodySmall = base.bodySmall.ibm(),
        labelLarge = base.labelLarge.ibm(), labelMedium = base.labelMedium.ibm(), labelSmall = base.labelSmall.ibm(),
    )
}
private val TYPO = Typography()

/** All Material shapes square, for EGA. */
private val CARRE = RoundedCornerShape(0.dp)
private val FORMES_EGA = Shapes(extraSmall = CARRE, small = CARRE, medium = CARRE, large = CARRE, extraLarge = CARRE)
private val FORMES = Shapes()

@Composable
fun CalepinTheme(contenu: @Composable () -> Unit) {
    BarresSysteme()
    val couleurs = if (P.clair) {
        lightColorScheme(
            primary = P.accent, onPrimary = Color.White, secondary = P.expediteur,
            background = P.fond, onBackground = P.texteFort, surface = P.menu, onSurface = P.texteFort,
            surfaceVariant = P.champ, onSurfaceVariant = P.texte,
            surfaceContainer = P.menu, surfaceContainerHigh = P.menu, surfaceContainerHighest = P.menu,
            surfaceContainerLow = P.menu, surfaceContainerLowest = P.menu,
            outline = P.textePale, outlineVariant = P.traitFin, error = P.danger,
        )
    } else {
        darkColorScheme(
            primary = P.accent, onPrimary = if (P.ega) Color.Black else Color.White, secondary = P.expediteur,
            background = P.fond, onBackground = P.texteFort, surface = P.fond, onSurface = P.texteFort,
            surfaceVariant = P.surface, onSurfaceVariant = P.texte,
            surfaceContainer = P.menu, surfaceContainerHigh = P.menu, surfaceContainerHighest = P.champ,
            outline = if (P.ega) P.texte else P.traitFin, outlineVariant = P.traitFin, error = P.danger,
        )
    }
    MaterialTheme(
        colorScheme = couleurs,
        typography = if (P.ega) TYPO_EGA else TYPO,
        shapes = if (P.carre) FORMES_EGA else FORMES,
        content = contenu,
    )
}
