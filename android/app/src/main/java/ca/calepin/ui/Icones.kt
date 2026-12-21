package ca.calepin.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/**
 * The desktop's icons (Lucide, from gpui-kit-assets), as stroked vectors
 * (24 × 24, stroke 2, round caps), so both apps show the same pictograms.
 */
object Icones {
    private fun rect(x: Float, y: Float, w: Float, h: Float, r: Float) =
        "M${x + r} ${y}H${x + w - r}A$r $r 0 0 1 ${x + w} ${y + r}V${y + h - r}A$r $r 0 0 1 ${x + w - r} ${y + h}" +
            "H${x + r}A$r $r 0 0 1 $x ${y + h - r}V${y + r}A$r $r 0 0 1 ${x + r} ${y}Z"

    private fun cercle(cx: Float, cy: Float, r: Float) =
        "M${cx - r} ${cy}A$r $r 0 1 0 ${cx + r} ${cy}A$r $r 0 1 0 ${cx - r} ${cy}Z"

    private fun ligne(x1: Float, y1: Float, x2: Float, y2: Float) = "M$x1 ${y1}L$x2 $y2"

    private fun icone(nom: String, vararg chemins: String, plein: List<String> = emptyList()): ImageVector {
        val b = ImageVector.Builder(nom, 24.dp, 24.dp, 24f, 24f)
        for (c in chemins) {
            b.addPath(
                addPathNodes(c), stroke = SolidColor(Color.Black), strokeLineWidth = 2f,
                strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
            )
        }
        for (c in plein) b.addPath(addPathNodes(c), fill = SolidColor(Color.Black))
        return b.build()
    }

    val etincelles by lazy { icone("etincelles", plein = listOf("M11,2C11.6,7.6 13.4,9.4 19,10C13.4,10.6 11.6,12.4 11,18C10.4,12.4 8.6,10.6 3,10C8.6,9.4 10.4,7.6 11,2Z M19,14C19.3,16 20,16.7 22,17C20,17.3 19.3,18 19,20C18.7,18 18,17.3 16,17C18,16.7 18.7,16 19,14Z M5,17C5.2,18.3 5.7,18.8 7,19C5.7,19.2 5.2,19.7 5,21C4.8,19.7 4.3,19.2 3,19C4.3,18.8 4.8,18.3 5,17Z")) }
    val partager by lazy { icone("share", cercle(18f,5f,3f), cercle(6f,12f,3f), cercle(18f,19f,3f), "M9 11L15 7 M9 13L15 17") }
    val menu by lazy { icone("menu", "M4 5h16", "M4 12h16", "M4 19h16") }
    val retour by lazy { icone("chevron-left", "m15 18-6-6 6-6") }
    val plus by lazy { icone("plus", "M5 12h14", "M12 5v14") }
    val chercher by lazy { icone("search", "m21 21-4.34-4.34", cercle(11f, 11f, 8f)) }
    val fermer by lazy { icone("x", "M18 6 6 18", "m6 6 12 12") }
    val crayon by lazy {
        icone(
            "pencil",
            "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z",
            "m15 5 4 4",
        )
    }
    val carnet by lazy { icone("notebook", "M2 6h4", "M2 10h4", "M2 14h4", "M2 18h4", rect(4f, 2f, 16f, 20f, 2f), "M16 2v20") }
    val carnetStylo by lazy {
        icone(
            "notebook-pen",
            "M13.4 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7.4", "M2 6h4", "M2 10h4", "M2 14h4", "M2 18h4",
            "M21.378 5.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z",
        )
    }
    val somme by lazy { icone("sigma", "M18 7V5a1 1 0 0 0-1-1H6.5a.5.5 0 0 0-.4.8l4.5 6a2 2 0 0 1 0 2.4l-4.5 6a.5.5 0 0 0 .4.8H17a1 1 0 0 0 1-1v-2") }
    val taches by lazy { icone("list-checks", "M13 5h8", "M13 12h8", "M13 19h8", "m3 17 2 2 4-4", "m3 7 2 2 4-4") }
    val dossier by lazy {
        icone("folder", "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z")
    }
    val dossierCrayon by lazy {
        icone(
            "folder-pen",
            "M2 11.5V5a2 2 0 0 1 2-2h3.9c.7 0 1.3.3 1.7.9l.8 1.2c.4.6 1 .9 1.7.9H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-9.5",
            "M11.378 13.626a1 1 0 1 0-3.004-3.004l-5.01 5.012a2 2 0 0 0-.506.854l-.837 2.87a.5.5 0 0 0 .62.62l2.87-.837a2 2 0 0 0 .854-.506z",
        )
    }
    val diese by lazy { icone("hash", ligne(4f, 9f, 20f, 9f), ligne(4f, 15f, 20f, 15f), ligne(10f, 3f, 8f, 21f), ligne(16f, 3f, 14f, 21f)) }
    val epingle by lazy {
        icone(
            "pin", "M12 17v5",
            "M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z",
        )
    }
    val desepingler by lazy {
        icone(
            "pin-off", "M12 17v5", "M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89", "m2 2 20 20",
            "M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11",
        )
    }
    val corbeille by lazy {
        icone("trash", "M10 11v6", "M14 11v6", "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "M3 6h18", "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2")
    }
    val caseVide by lazy { icone("square", rect(3f, 3f, 18f, 18f, 2f)) }
    val caseCochee by lazy { icone("square-check", rect(3f, 3f, 18f, 18f, 2f), "m16 9-5.5 5.5L8 12") }
    val calendrier by lazy {
        icone(
            "calendar-clock", "M16 14v2.2l1.6 1", "M16 2v3", "M21 7.338V5a2 2 0 00-2-2H5a2 2 0 00-2 2v14a2 2 0 002 2h2.338",
            "M3 9h5.859", "M8 2v3", cercle(16f, 16f, 6f),
        )
    }
    val photos by lazy {
        icone(
            "images", "m22 11-1.296-1.296a2.4 2.4 0 0 0-3.408 0L11 16", "M4 8a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2",
            rect(8f, 2f, 14f, 14f, 2f), plein = listOf(cercle(13f, 7f, 1f)),
        )
    }
    val ajouterImage by lazy {
        icone(
            "image-plus", "M16 5h6", "M19 2v6", "M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7.5",
            "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21", cercle(9f, 9f, 2f),
        )
    }
    val actions by lazy { icone("ellipsis", cercle(5f, 12f, 1f), cercle(12f, 12f, 1f), cercle(19f, 12f, 1f)) }
    val archive by lazy { icone("archive", rect(2f, 3f, 20f, 5f, 1f), "M4 8v12h16V8M10 12h4") }
    val horloge by lazy { icone("clock", "M12 6v6l4 2", cercle(12f, 12f, 10f)) }
    val reglages by lazy {
        icone(
            "settings",
            "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915",
            cercle(12f, 12f, 3f),
        )
    }
    val boucles by lazy {
        icone(
            "circle-dashed", "M10.1 2.182a10 10 0 0 1 3.8 0", "M13.9 21.818a10 10 0 0 1-3.8 0", "M17.609 3.721a10 10 0 0 1 2.69 2.7",
            "M2.182 13.9a10 10 0 0 1 0-3.8", "M20.279 17.609a10 10 0 0 1-2.7 2.69", "M21.818 10.1a10 10 0 0 1 0 3.8",
            "M3.721 6.391a10 10 0 0 1 2.7-2.69", "M6.391 20.279a10 10 0 0 1-2.69-2.7",
        )
    }
    val sablier by lazy {
        icone(
            "hourglass", "M5 22h14", "M5 2h14", "M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22",
            "M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2",
        )
    }
    val promesse by lazy { icone("redo", "M21 7v6h-6", "M3 17a9 9 0 0 1 9-9 9 9 0 0 1 6 2.3l3 2.7") }
    val question by lazy {
        icone(
            "message-circle-question-mark",
            "M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719",
            "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3", "M12 17h.01",
        )
    }
    val ciseaux by lazy { icone("scissors", cercle(6f, 6f, 3f), "M8.12 8.12 12 12", "M20 4 8.12 15.88", cercle(6f, 18f, 3f), "M14.8 14.8 20 20") }
    val oeil by lazy { icone("eye", "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0", cercle(12f, 12f, 3f)) }
    val oeilBarre by lazy {
        icone(
            "eye-off", "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49",
            "M14.084 14.158a3 3 0 0 1-4.242-4.242",
            "M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143", "m2 2 20 20",
        )
    }
    val copier by lazy { icone("copy", rect(8f, 8f, 14f, 14f, 2f), "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2") }
    val cle by lazy {
        icone(
            "key-round",
            "M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z",
            plein = listOf(cercle(16.5f, 7.5f, .5f)),
        )
    }
    val synchro by lazy {
        icone(
            "refresh-cw", "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", "M21 3v5h-5",
            "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", "M8 16H3v5",
        )
    }
    val telecharger by lazy { icone("download", "M12 15V3", "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", "m7 10 5 5 5-5") }
    val televerser by lazy { icone("upload", "M12 3v12", "m17 8-5-5-5 5", "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4") }
    val restaurer by lazy { icone("rotate-ccw", "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8", "M3 3v5h5") }
    val auBas by lazy { icone("arrow-down-to-line", "M12 17V3", "m6 11 6 6 6-6", "M19 21H5") }
    val glisser by lazy { icone("move-horizontal", "m18 8 4 4-4 4", "M2 12h20", "m6 8-4 4 4 4") }
    val versDroite by lazy { icone("arrow-right", "M5 12h14", "m12 5 7 7-7 7") }
    val versGauche by lazy { icone("arrow-left", "m12 19-7-7 7-7", "M19 12H5") }
    val coche by lazy { icone("check", "M20 6 9 17l-5-5") }
    val langues by lazy { icone("languages", "m5 8 6 6", "m4 14 6-6 2-3", "M2 5h12", "M7 2h1", "m22 22-5-10-5 10", "M14 18h6") }
    /** Lucide « contrast »: the theme choice. */
    val theme by lazy { icone("contrast", cercle(12f, 12f, 10f), plein = listOf("M12 18a6 6 0 0 0 0-12v12z")) }
    val telephone by lazy { icone("smartphone", rect(5f, 2f, 14f, 20f, 2f), "M12 18h.01") }
    val info by lazy { icone("info", cercle(12f, 12f, 10f), "M12 16v-4", "M12 8h.01") }
    val wifi by lazy { icone("wifi", "M12 20h.01", "M2 8.82a15 15 0 0 1 20 0", "M5 12.859a10 10 0 0 1 14 0", "M8.5 16.429a5 5 0 0 1 7 0") }
    val gomme by lazy {
        icone(
            "eraser",
            "M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21",
            "m5.082 11.09 8.828 8.828",
        )
    }
}
