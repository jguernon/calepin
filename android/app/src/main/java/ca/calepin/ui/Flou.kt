package ca.calepin.ui

import android.os.Build
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.Icon
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import ca.calepin.t
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeSourceSelection
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.HazeColorEffect
import dev.chrisbanes.haze.blur.hazeBlur
import dev.chrisbanes.haze.glass.GlassStyle
import dev.chrisbanes.haze.glass.hazeGlass
import dev.chrisbanes.haze.hazeSource
import kotlinx.coroutines.flow.collectLatest

// ---- Blur and glass (Haze): copied from Jasette's Flou.kt (dark theme only) ----
//
// A single HazeState for the whole app ([LocalFlou]). Sources by key:
//  - FOND: the window background, under everything else;
//  - LISTE: the screen's content (the notes list, the note…), what the
//    floating bars, the drawer and the + button blur.

/** The app's blur state, provided by [App]. */
val LocalFlou = staticCompositionLocalOf<HazeState?> { null }

const val FLOU_FOND = "fond"
const val FLOU_LISTE = "liste"

/** What the effects see: the background and the screen's content. */
val SELECTION_LISTE: HazeSourceSelection = HazeSourceSelection.Behind.where { it.key == FLOU_FOND || it.key == FLOU_LISTE }

/** A blur source; without a provided state, nothing. */
fun Modifier.sourceFlou(etat: HazeState?, cle: String, z: Float = 1f): Modifier =
    if (etat == null) this else hazeSource(etat, zIndex = z, key = cle)

/** A floating bar's veil: the menu color, barely tinted with accent (Jasette's values). */
private fun voileBarre(opacite: Float): Color = lerp(P.menu, P.accent, 0.05f).copy(alpha = opacite)

/**
 * The bars' style: 24 dp blur, little grain, the theme's veil on top.
 * Below Android 12 (API 31), Haze doesn't blur: a semi-opaque background instead.
 */
private val stylesBarre = mutableMapOf<Pair<Theme, Boolean>, HazeBlurStyle>()
private fun styleBarre(leger: Boolean) = stylesBarre.getOrPut(Apparence.theme to leger) {
    HazeBlurStyle {
        blurRadius(if (leger) 14.dp else 24.dp)
        noiseFactor(0.05f)
        colorEffects(listOf(HazeColorEffect.tint(voileBarre(if (leger) 0.48f else 0.68f))))
        fallbackColorEffect(HazeColorEffect.tint(voileBarre(0.94f)))
    }
}

/** A blurred floating bar or panel: the blur of the content behind it ([opaque] without state). */
@Composable
fun Modifier.barreFloutee(selection: HazeSourceSelection = SELECTION_LISTE, opaque: Color = P.liste, leger: Boolean = false): Modifier {
    val etat = LocalFlou.current
    if (etat == null || P.ega) return if (opaque.alpha > 0f) background(opaque) else this
    return hazeBlur(HazeInput.Sources(etat, selection), styleBarre(leger))
}

/** The drawer's frosted glass: the bar's blur, a little more opaque (text on top must stay readable). */
private val stylesTiroir = mutableMapOf<Theme, HazeBlurStyle>()
private val STYLE_TIROIR: HazeBlurStyle get() = stylesTiroir.getOrPut(Apparence.theme) {
    HazeBlurStyle {
        blurRadius(28.dp)
        noiseFactor(0.06f)
        colorEffects(listOf(HazeColorEffect.tint(voileBarre(0.74f))))
        fallbackColorEffect(HazeColorEffect.tint(voileBarre(0.96f)))
    }
}

@Composable
fun Modifier.verreTiroir(): Modifier {
    val etat = LocalFlou.current
    if (etat == null || P.ega) return background(P.liste)
    return hazeBlur(HazeInput.Sources(etat, SELECTION_LISTE), STYLE_TIROIR)
}

/** Behind an open popup: the content blurred and a little darkened. */
private val STYLE_VOILE = HazeBlurStyle {
    blurRadius(18.dp)
    noiseFactor(0.04f)
    colorEffects(listOf(HazeColorEffect.tint(Color.Black.copy(alpha = 0.28f))))
    fallbackColorEffect(HazeColorEffect.tint(Color.Black.copy(alpha = 0.55f)))
}

@Composable
fun Modifier.voileFlou(): Modifier {
    val etat = LocalFlou.current ?: return background(Color.Black.copy(alpha = 0.55f))
    return hazeBlur(HazeInput.Sources(etat, SELECTION_LISTE), STYLE_VOILE)
}

/**
 * A value from 0 to 1 that follows [condition] with a short animation, without ever
 * recomposing the caller (read at draw time).
 */
@Composable
fun rememberApparition(dureeMs: Int = 180, condition: () -> Boolean): State<Float> {
    val actuelle by rememberUpdatedState(condition)
    val a = remember { Animatable(if (condition()) 1f else 0f) }
    LaunchedEffect(Unit) {
        snapshotFlow { actuelle() }.collectLatest { a.animateTo(if (it) 1f else 0f, tween(dureeMs)) }
    }
    return a.asState()
}

// ---- The shadow under the top bar of scrolling screens (only once scrolled) ----

private const val DUREE_OMBRE_HAUT = 150
private val HAUTEUR_OMBRE_HAUT = 28.dp

@Composable
fun Modifier.ombreHaut(etat: LazyListState): Modifier {
    val visible = rememberApparition(DUREE_OMBRE_HAUT) {
        !(etat.firstVisibleItemIndex == 0 && etat.firstVisibleItemScrollOffset == 0)
    }
    return fonduBords(HAUTEUR_OMBRE_HAUT, hautVisible = visible)
}

@Composable
fun Modifier.ombreHaut(etat: ScrollState): Modifier {
    val visible = rememberApparition(DUREE_OMBRE_HAUT) { etat.value != 0 }
    return fonduBords(HAUTEUR_OMBRE_HAUT, hautVisible = visible)
}

/** The edge fade of a scrolling list: a transparency mask (DstIn) on the content, off-screen. */
fun Modifier.fonduBords(
    hauteur: Dp,
    hautVisible: State<Float>?,
    basVisible: State<Float>? = null,
): Modifier = graphicsLayer {
    val actif = (hautVisible?.value ?: 0f) > 0f || (basVisible?.value ?: 0f) > 0f
    compositingStrategy = if (actif) CompositingStrategy.Offscreen else CompositingStrategy.Auto
}.drawWithCache {
    val f = hauteur.toPx()
    onDrawWithContent {
        drawContent()
        val h = hautVisible?.value ?: 0f
        if (h > 0f) {
            drawRect(
                Brush.verticalGradient(listOf(Color.Black.copy(alpha = 1f - h), Color.Black), startY = 0f, endY = f),
                topLeft = Offset.Zero, size = Size(size.width, f), blendMode = BlendMode.DstIn,
            )
        }
        val b = basVisible?.value ?: 0f
        if (b > 0f) {
            val y1 = size.height
            drawRect(
                Brush.verticalGradient(listOf(Color.Black, Color.Black.copy(alpha = 1f - b)), startY = y1 - f, endY = y1),
                topLeft = Offset(0f, y1 - f), size = Size(size.width, f), blendMode = BlendMode.DstIn,
            )
        }
    }
}

/** The ✨ button's clear liquid glass (Jasette's Continuite.kt): no tint, just the glass. */
private val STYLE_CLAIR = GlassStyle.regular.then {
    shape(RoundedCornerShape(16.dp))
    tint(Color.White.copy(alpha = 0.10f))
    specularIntensity(0.45f)
    edgeShadow(Color.Black.copy(alpha = 0.22f))
}

/**
 * A clear liquid glass chip (Jasette's `verreClair`): haze-glass where available
 * (API 31+), otherwise a light veil; on top, the top edge highlight and a light rim.
 */
fun Modifier.verreClair(
    etat: HazeState?,
    forme: androidx.compose.ui.graphics.Shape = RoundedCornerShape(16.dp),
): Modifier =
    this
        .shadow(8.dp, forme, ambientColor = Color.Black.copy(alpha = 0.3f), spotColor = Color.Black.copy(alpha = 0.4f))
        .then(
            if (etat != null && Build.VERSION.SDK_INT >= 31) {
                Modifier.hazeGlass(HazeInput.Sources(etat, SELECTION_LISTE), STYLE_CLAIR)
            } else {
                Modifier.background(Color.White.copy(alpha = 0.16f), forme)
            },
        )
        .clip(forme)
        .drawWithCache {
            val trait = 1.dp.toPx()
            val lisere = Brush.verticalGradient(
                0f to Color.White.copy(alpha = 0.45f),
                0.5f to Color.White.copy(alpha = 0.08f),
                1f to Color.White.copy(alpha = 0.18f),
            )
            val reflet = Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.25f), Color.Transparent), startY = 0f, endY = size.height * 0.45f)
            onDrawWithContent {
                drawRect(reflet, size = Size(size.width, size.height * 0.45f))
                val r = 16.dp.toPx() - trait / 2f
                drawRoundRect(
                    lisere, topLeft = Offset(trait / 2f, trait / 2f),
                    size = Size(size.width - trait, size.height - trait),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(r, r), style = Stroke(trait),
                )
                drawContent()
            }
        }

/**
 * Jasette's « Nouveau » floating button: the clear liquid glass tinted with the
 * accent, a soft white glow, a white +, and the same bounce on touch.
 */
@Composable
fun BoutonNouveau(description: String = t("Nouvelle note"), onClick: () -> Unit) {
    val interactions = remember { MutableInteractionSource() }
    val presse by interactions.collectIsPressedAsState()
    val echelle = animateFloatAsState(
        if (presse) 0.9f else 1f,
        spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
        label = "echelle",
    )
    val forme = RoundedCornerShape(16.dp)
    Box(
        Modifier
            .graphicsLayer {
                scaleX = echelle.value
                scaleY = echelle.value
            }
            .size(56.dp)
            .shadow(2.dp, forme, ambientColor = Color.White, spotColor = Color.White.copy(alpha = 0.2f))
            .verreClair(LocalFlou.current, forme)
            .background(P.accent.copy(alpha = 0.35f))
            .clickable(interactionSource = interactions, indication = ripple(color = Color.White), onClick = onClick)
            .semantics { role = Role.Button },
        contentAlignment = Alignment.Center,
    ) {
        Icon(Icons.Filled.Add, description, tint = Color.White, modifier = Modifier.size(28.dp))
    }
}
