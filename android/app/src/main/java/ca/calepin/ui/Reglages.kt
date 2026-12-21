package ca.calepin.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.BuildConfig
import ca.calepin.Depot
import ca.calepin.Echange
import ca.calepin.Langue
import ca.calepin.Synchro
import ca.calepin.t
import kotlinx.coroutines.delay
import java.net.Inet4Address
import java.net.NetworkInterface
import java.time.LocalDate

/** A group of settings (Jasette's `Groupe`): a card of radius 16. */
@Composable
fun Groupe(contenu: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().carte(16.dp), content = contenu)
}

/** A selectable row (Jasette's `ChoixRangee`): icon, title, detail, check mark if [actif]. */
@Composable
fun ChoixRangee(icone: ImageVector, titre: String, detail: String, actif: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icone, null, tint = if (actif) P.accent else P.textePale, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(titre, color = P.texteFort, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
            if (detail.isNotEmpty()) Text(detail, color = P.textePale, fontSize = 13.sp)
        }
        if (actif) Icon(Icones.coche, null, tint = P.accent, modifier = Modifier.size(20.dp))
    }
}

/** A section's title above its group (Jasette's settings: pale, semibold). */
@Composable
private fun TitreGroupe(texte: String) {
    Text(texte, color = P.textePale, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 6.dp, top = 18.dp, bottom = 6.dp))
}

@Composable
private fun Note(texte: String) {
    Text(texte, color = P.textePale, fontSize = 13.sp, modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp))
}

/** This phone's addresses on the local network (to type on another device elsewhere). */
private fun adressesLocales(): List<String> = runCatching {
    NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }
        .flatMap { it.inetAddresses.toList() }.filterIsInstance<Inet4Address>().mapNotNull { it.hostAddress }
}.getOrDefault(emptyList())

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EcranReglages() {
    val uriHandler = LocalUriHandler.current
    val ctx = LocalContext.current
    // Settings follow the store (sync code, peers): re-read on every change.
    @Suppress("UNUSED_VARIABLE") val v = Depot.version
    var tic by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(1000)
            tic++
        }
    }
    val exporter = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching { ctx.contentResolver.openOutputStream(uri)?.use { Echange.exporter(Depot.m, it) } }
            .onSuccess { n -> Depot.annoncer(if (Langue.anglais) "$n note(s) exported" else "$n note(s) exportée(s)") }
            .onFailure { Depot.annoncer(it.message ?: t("Erreur")) }
    }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching { ctx.contentResolver.openInputStream(uri)?.use { Echange.importer(Depot.m, it) } }
            .onSuccess { r ->
                Depot.recharger()
                val (a, s) = r ?: (0 to 0)
                Depot.annoncer(if (Langue.anglais) "$a note(s) imported, $s already up to date" else "$a note(s) importée(s), $s déjà à jour")
            }
            .onFailure { Depot.annoncer(it.message ?: t("Erreur")) }
    }
    Column(
        Modifier.fillMaxSize().background(P.fil).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp),
    ) {
        // ---- language
        NomPartage()
        TitreGroupe(t("Langue"))
        Groupe {
            ChoixRangee(Icones.langues, t("Automatique"), t("La langue du téléphone"), Langue.choix == "auto") { Langue.choisir("auto") }
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.langues, "Français", "", Langue.choix == "fr") { Langue.choisir("fr") }
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.langues, "English", "", Langue.choix == "en") { Langue.choisir("en") }
        }

        // ---- theme (Jasette's: dark, light, EGA)
        TitreGroupe(t("Thème"))
        Groupe {
            ChoixRangee(Icones.theme, t("Sombre"), "", Apparence.theme == Theme.SOMBRE) { Apparence.choisir(Theme.SOMBRE) }
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.theme, t("Clair"), "", Apparence.theme == Theme.CLAIR) { Apparence.choisir(Theme.CLAIR) }
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.theme, "EGA", "", Apparence.theme == Theme.EGA) { Apparence.choisir(Theme.EGA) }
        }

        // ---- text size
        TitreGroupe(t("Taille du texte"))
        Groupe { ChoixTaille() }

        // ---- tasks: a box, or sliding the row
        TitreGroupe(t("Tâches"))
        Groupe { ChoixGesteTaches() }

        // ---- sync
        TitreGroupe(t("Synchro entre appareils"))
        Groupe {
            Note(t("Tes notes restent chez toi, chiffrées de bout en bout. Sur le serveur Calepin (un ordinateur toujours allumé), clique « Jumeler un appareil », puis écris ici son adresse et le code affiché."))
            val coffre = Synchro.coffre(Depot.m)
            if (coffre != null) {
                val serveur = Synchro.pairsManuels(Depot.m).joinToString(", ")
                Note(if (serveur.isEmpty()) t("Jumelé · sur le même Wi-Fi seulement") else (if (Langue.anglais) "Paired with the server $serveur" else "Jumelé au serveur $serveur"))
                key(tic) {
                    val st = etatLong()
                    if (st.isNotEmpty()) Note(st)
                }
                FlowRow(
                    Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Bouton(t("Synchroniser"), primaire = true) {
                        Synchro.maintenant()
                        Depot.annoncer(t("Synchro lancée"))
                    }
                    Bouton(t("Se déjumeler"), couleurTexte = P.danger) { Depot.dejumeler() }
                }
            } else {
                var adresse by remember { mutableStateOf(Synchro.pairsManuels(Depot.m).firstOrNull() ?: "") }
                var code by remember { mutableStateOf("") }
                Row(Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
                    ChampTexte(adresse, t("ex. : mon-serveur.tail1234.ts.net"), Modifier.weight(1f)) { adresse = it }
                }
                Row(Modifier.padding(horizontal = 16.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    ChampTexte(code, t("Code à 6 chiffres"), Modifier.weight(1f)) { code = it }
                    Spacer(Modifier.width(8.dp))
                    Bouton(t("Jumeler"), primaire = true) { Depot.jumeler(adresse, code) { code = "" } }
                }
            }
            val ips = remember { adressesLocales() }
            if (ips.isNotEmpty() && Synchro.portServi() > 0) {
                Note((if (Langue.anglais) "This phone: " else "Ce téléphone : ") + ips.joinToString(", ") { "$it:${Synchro.portServi()}" })
            }
            Spacer(Modifier.height(8.dp))
        }

        // ---- data
        TitreGroupe(t("Données"))
        Groupe {
            Note(t("Tout est sur cet appareil. Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons, aussi celle du Calepin de l'ordinateur."))
            ChoixRangee(Icones.telecharger, t("Exporter tout…"), "calepin-export.json + images/", false) {
                exporter.launch("calepin-${LocalDate.now()}.zip")
            }
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.televerser, t("Importer…"), t("Un .zip exporté par Calepin"), false) {
                importer.launch(arrayOf("application/zip", "application/octet-stream", "*/*"))
            }
        }

        // ---- app icon, as in Jasette
        TitreGroupe(t("Icône de l'app"))
        Groupe { ChoixIcone() }

        // ---- about
        TitreGroupe(t("À propos"))
        Groupe {
            ChoixRangee(Icones.info, "Calepin ${BuildConfig.VERSION_NAME}", t("Par Jonathan Guernon"), false) {}
            HorizontalDivider(Modifier.padding(start = 52.dp), color = P.traitFin)
            ChoixRangee(Icones.info, t("Politique de confidentialité"), t("Ouvrir dans le navigateur"), false) {
                val url = "https://jguernon.github.io/calepin/privacy.html"
                try {
                    uriHandler.openUri(url)
                } catch (_: IllegalArgumentException) {
                    Depot.annoncer(url)
                }
            }
        }
        // The page goes on behind the bottom bar: room to read its end above it.
        Spacer(Modifier.height(170.dp))
    }
}

/** The desktop's full sync line (« Synchro 14:02 · 1/1 appareil(s) »). */
private fun etatLong(): String {
    val st = Synchro.etat
    val p = st.split(' ', limit = 4)
    return when (p.firstOrNull()) {
        "ok" -> if (Langue.anglais) "Synced ${p.getOrElse(3) { "" }} · ${p.getOrElse(1) { "0" }}/${p.getOrElse(2) { "0" }} device(s)"
        else "Synchro ${p.getOrElse(3) { "" }} · ${p.getOrElse(1) { "0" }}/${p.getOrElse(2) { "0" }} appareil(s)"
        "err" -> (if (Langue.anglais) "Sync: " else "Synchro : ") + st.drop(4)
        "searching" -> t("Synchro : cherche tes appareils…")
        else -> ""
    }
}

/** The manifest's two launchers: only one is active at a time. */
private const val LANCEUR_SOMBRE = "ca.calepin.LanceurSombre"
private const val LANCEUR_BLANC = "ca.calepin.LanceurBlanc"

internal fun iconeBlanche(ctx: Context): Boolean =
    ctx.packageManager.getComponentEnabledSetting(android.content.ComponentName(ctx, LANCEUR_BLANC)) ==
        android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_ENABLED

/** Changes the launcher icon: enables one alias, disables the other (without closing the app). */
private fun choisirIcone(ctx: Context, blanche: Boolean) {
    val pm = ctx.packageManager
    val activer = android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_ENABLED
    val desactiver = android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_DISABLED
    val garder = android.content.pm.PackageManager.DONT_KILL_APP
    // Enable the new one first: there is always at least one launcher.
    pm.setComponentEnabledSetting(android.content.ComponentName(ctx, if (blanche) LANCEUR_BLANC else LANCEUR_SOMBRE), activer, garder)
    pm.setComponentEnabledSetting(android.content.ComponentName(ctx, if (blanche) LANCEUR_SOMBRE else LANCEUR_BLANC), desactiver, garder)
    ca.calepin.Widgets.rafraichir()
}

@Composable
private fun ChoixIcone() {
    val ctx = LocalContext.current
    var blanche by remember { mutableStateOf(iconeBlanche(ctx)) }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)) {
        for ((valeur, nom, res) in listOf(
            Triple(false, t("Sombre"), ca.calepin.R.mipmap.ic_launcher),
            Triple(true, t("Blanche"), ca.calepin.R.mipmap.ic_launcher_blanc),
        )) {
            val choisie = blanche == valeur
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier
                    .clip(forme(16.dp))
                    .background(if (choisie) P.accent.copy(alpha = 0.18f) else androidx.compose.ui.graphics.Color.Transparent)
                    .clickable { choisirIcone(ctx, valeur); blanche = valeur }
                    .padding(12.dp),
            ) {
                // The adaptive icon doesn't go through painterResource: draw the launcher's drawable.
                val dessin = remember(res) { androidx.core.content.ContextCompat.getDrawable(ctx, res) }
                androidx.compose.foundation.Canvas(Modifier.size(64.dp)) {
                    dessin?.let {
                        it.setBounds(0, 0, size.width.toInt(), size.height.toInt())
                        it.draw(drawContext.canvas.nativeCanvas)
                    }
                }
                Spacer(Modifier.height(6.dp))
                Text(nom, color = if (choisie) P.texteFort else P.texte, fontSize = 13.sp)
            }
        }
    }
    Note(t("Le lanceur peut prendre quelques secondes à montrer la nouvelle icône."))
}
