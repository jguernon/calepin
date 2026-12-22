package ca.calepin.ui

import android.content.Context
import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.contextmenu.builder.item
import androidx.compose.foundation.text.contextmenu.modifier.appendTextContextMenuComponents
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.sp
import ca.calepin.t
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.ui.Alignment
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.TextFieldValue
import ca.calepin.Analyse
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.chrisbanes.haze.rememberHazeState
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Secrets
import ca.calepin.Synchro
import kotlinx.coroutines.*
import org.json.JSONArray
import org.json.JSONObject
import java.net.URL
import java.util.UUID
import javax.net.ssl.HttpsURLConnection

private const val BASE = "https://calepinnote.net/n/#"
private const val CUSTOM = "calepin://shared/#"
private fun uuid() = UUID.randomUUID().toString().replace("-", "")
internal fun partageTexte(fr: String, en: String) = if (Langue.anglais) en else fr

internal fun clePartage(url: String): String? {
    val prefix = listOf(BASE, CUSTOM).firstOrNull { url.startsWith(it) } ?: return null
    return url.removePrefix(prefix).takeIf { it.matches(Regex("[a-zA-Z0-9_-]{43}")) }
}

internal data class Destination(val note: Note? = null, val invite: String? = null)
internal object Partages {
    val apercus = mutableStateMapOf<String, String>()
    fun apercu(id: String) = liens.firstOrNull { it.source == id && id.isNotEmpty() }?.let { apercus[it.invite] }

    var destination by mutableStateOf<Destination?>(null)
    internal var liens by mutableStateOf(emptyList<Lien>())
        private set
    var nomSynchro by mutableStateOf("")
        private set

    @Synchronized fun nommer(ctx: Context, nom: String) {
        if (nom == ctx.stock().getString("nom", "")) return
        ctx.stock().edit().putString("nom", nom).putLong("named", System.currentTimeMillis()).apply()
        nomSynchro = nom
        Synchro.maintenant()
    }
    val nombre get() = liens.size

    @Synchronized fun charger(ctx: Context) {
        nomSynchro = ctx.stock().getString("nom", "").orEmpty()
        val a = JSONArray(ctx.stock().getString("liens", "[]")!!)
        liens = List(a.length()) { Lien.lire(a.getJSONObject(it)) }
    }
    private fun registre(ctx: Context): Registre {
        charger(ctx)
        return Registre(liens, ctx.stock().getStringSet("retires", emptySet()).orEmpty(),
            nomSynchro, ctx.stock().getLong("named", if (nomSynchro.isBlank()) 0L else 1L))
    }

    private fun sauver(ctx: Context, r: Registre) {
        ctx.stock().edit().putString("liens", r.tableau().toString())
            .putStringSet("retires", r.retires).putString("nom", r.nom).putLong("named", r.date).apply()
        nomSynchro = r.nom
        liens = r.liens
    }

    @Synchronized fun memoriser(ctx: Context, l: Lien?, invite: String?) {
        val local = registre(ctx)
        if (l == null) {
            if (invite != null && liens.any { it.invite == invite })
                sauver(ctx, local.fusion(Registre(emptyList(), setOf(invite))))
        } else {
            sauver(ctx, Registre(listOf(l), emptySet()).fusion(local))
        }
    }

    @Synchronized fun instantane(ctx: Context, c: ca.calepin.Coffre) = registre(ctx).sceller(c)

    @Synchronized fun recevoir(ctx: Context, c: ca.calepin.Coffre, blob: String): String? {
        val distant = Registre.ouvrir(c, blob)
        val local = registre(ctx)
        val resultat = local.fusion(distant)
        if (resultat != local) sauver(ctx, resultat)
        return if (distant.fusion(resultat) != distant) resultat.sceller(c) else null
    }

    fun partagee(id: String) = liens.any { it.source == id }
    fun consulter(id: String) {
        destination = Destination(invite = liens.firstOrNull { it.source == id }?.invite)
    }
    fun liste() { destination = Destination() }
    fun creer(note: Note) { destination = Destination(note = note) }
    fun ouvrir(url: String) {
        clePartage(url)?.let { destination = Destination(invite = it) }
    }
}

private fun Context.stock() = getSharedPreferences("partages", Context.MODE_PRIVATE)

@Composable
internal fun NomPartage() {
    val ctx = LocalContext.current
    var nom by remember { mutableStateOf(Partages.nomSynchro) }
    LaunchedEffect(Partages.nomSynchro) {
        if (nom.trim() != Partages.nomSynchro) nom = Partages.nomSynchro
    }
    OutlinedTextField(nom, {
        if (it.length <= 40) {
            nom = it
            Partages.nommer(ctx, nom.trim())
        }
    }, label = { Text(partageTexte("Nom de partage", "Sharing name")) }, singleLine = true,
        modifier = Modifier.fillMaxWidth())
}

internal data class Lien(val invite: String, val key: String, val source: String, val nom: String, val titre: String) {
    fun json() = JSONObject().put("invite", invite).put("key", key).put("source", source)
        .put("name", nom).put("title", titre)
    companion object {
        fun lire(o: JSONObject) = Lien(o.getString("invite"), o.getString("key"), o.getString("source"),
            o.getString("name"), o.getString("title"))
    }
}

private class Rejet(val status: Int) : Exception()

private suspend fun appel(data: JSONObject): JSONObject = withContext(Dispatchers.IO) {
    val c = URL("https://calepinnote.net/api").openConnection() as HttpsURLConnection
    try {
        c.connectTimeout = 10000
        c.readTimeout = 15000
        c.instanceFollowRedirects = false
        c.requestMethod = "POST"
        c.doOutput = true
        c.setRequestProperty("Content-Type", "application/json")
        c.outputStream.use { it.write(data.toString().toByteArray()) }
        if (c.responseCode != 200) throw Rejet(c.responseCode)
        JSONObject(c.inputStream.bufferedReader().use { it.readText() })
    } finally { c.disconnect() }
}

private fun Context.envoyer(invite: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, BASE + invite)
    startActivity(Intent.createChooser(send, partageTexte("Partager", "Share")))
}

private fun encre(i: Int) = couleur((if (P.clair) listOf(0x1656a6L,0xa2400dL,0x156559L,0x73369dL,0x805700L,0x963566L)
    else listOf(0x9bccffL,0xffbd8bL,0x91e6ccL,0xd6b2ffL,0xffd66aL,0xffaccbL))[if (i == 0) 0 else 1+(i-1)%5])

@Composable
internal fun EcranPartage() {
    val dest = Partages.destination ?: return
    var bloquer by remember { mutableStateOf(false) }
    Dialog(onDismissRequest = { if (!bloquer) Partages.destination = null }, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        key(dest) { ContenuPartage(dest) { bloquer = it } }
    }
}

@Composable
private fun ContenuPartage(dest: Destination, bloquer: (Boolean) -> Unit) {
    val ctx = LocalContext.current
    val stock = ctx.stock()
    val scope = rememberCoroutineScope()
    val auteur = remember {
        stock.getString("auteur", null) ?: uuid().also { stock.edit().putString("auteur", it).apply() }
    }
    val liens = Partages.liens
    val lien = dest.invite?.let { code -> liens.find { it.invite == code } ?: Lien(code, code, "", "", "") }
    var page by remember { mutableStateOf<JSONObject?>(null) }
    var erreur by remember { mutableStateOf("") }
    var nom by remember(Partages.nomSynchro) { mutableStateOf(Partages.nomSynchro) }
    val cleBrouillon = "draft:" + dest.invite
    val brouillon = remember { stock.getString(cleBrouillon, null)?.let { JSONObject(it) } }
    var champ by remember { mutableStateOf(TextFieldValue(brouillon?.getString("text").orEmpty())) }
    val texte by remember { derivedStateOf { champ.text } }
    var enTaches by remember { mutableStateOf(false) }
    val session = remember { brouillon?.getString("session") ?: uuid() }
    var modifie by remember { mutableStateOf(brouillon != null) }
    var occupe by remember { mutableStateOf(false) }
    var confirmer by remember { mutableStateOf(false) }
    var disparu by remember { mutableStateOf(false) }

    suspend fun memoriser(l: Lien?) {
        val avant = Partages.liens
        Partages.memoriser(ctx, l, dest.invite)
        if (Partages.liens != avant) withContext(Dispatchers.IO) {
            Synchro.publierPartages(Depot.m)
        }
    }

    suspend fun agir(op: String, mode: String = "", id: Int = 0, nouvelle: Boolean = false, tache: Analyse.Tache? = null,
                     suppression: Pair<String, String>? = null) {
        if (occupe || nom.isBlank() || disparu) return
        occupe = true
        if (op != "read") bloquer(true)
        try {
            if (op != "read" || page == null) Partages.nommer(ctx, nom.trim())
            val req = JSONObject().put("op", op).put("key", lien?.key)
            req.put("name", nom.trim())
            if (op == "invite") req.put("first", lien!!.invite).put("additional", nouvelle)
                .put("expected", page?.optInt("seats"))
            if (lien != null && lien.source.isEmpty()) {
                val id = "seat:" + lien.invite
                val preuve = if (lien.key != lien.invite) lien.key else stock.getString(id, null)
                    ?: (uuid() + uuid()).take(43).also { stock.edit().putString(id, it).apply() }
                req.put("key", lien.invite).put("proof", preuve)
            }
            when (op) {
                "create", "update" -> {
                    val n = dest.note ?: Depot.note(lien?.source) ?: throw Rejet(410)
                    if (Secrets.detecter(n.body).any { it.genre == Secrets.Genre.MOT_DE_PASSE && Secrets.empreinte(it.valeur) in n.secretsYes }) throw Rejet(403)
                    req.put("title", n.title).put("body", n.body).put("mode", mode)
                }
                "read", "write", "task", "erase" -> {
                    suppression?.let { (avant, apres) ->
                        req.put("post", id).put("before", avant).put("text", apres)
                    }
                    if (tache != null) req.put("post", id).put("line", tache.ligne)
                        .put("label", tache.texte).put("done", !tache.faite)
                    req.put("session", session).put("author", auteur)
                    if (op == "write") req.put("text", texte)
                }
                "remove" -> req.put("id", id)
            }
            val res = appel(req)
            erreur = ""
            when (op) {
                "create" -> {
                    val n = dest.note!!
                    val nouveau = Lien(res.getString("invite"), res.getString("key"), n.id, nom.trim(), n.title)
                    memoriser(nouveau)
                    Partages.destination = Destination(invite = nouveau.invite)
                    ctx.envoyer(nouveau.invite)
                }
                "invite" -> {
                    ctx.envoyer(res.getString("invite"))
                    page = page?.let { JSONObject(it.toString()).put("seats", res.getInt("seats")).put("used", res.getInt("used")) }
                }
                "revoke" -> {
                    stock.edit().remove(cleBrouillon).apply()
                    memoriser(null)
                    Partages.liste()
                }
                else -> {
                    val actuel = lien!!.copy(key = req.optString("proof", lien.key), nom = res.getString("name"), titre = res.getString("title"))
                    if (page == null || page?.optString("title") != actuel.titre || page?.optString("name") != actuel.nom)
                        memoriser(actuel)
                    if (!modifie && (page?.optInt("active", -1) ?: -1) >= 0 && res.optInt("active", -1) < 0)
                        champ = TextFieldValue()
                    page = res
                    Partages.apercus[actuel.invite] = buildString {
                        append(res.getString("body"))
                        val ajouts = res.getJSONArray("posts")
                        for (i in 0 until ajouts.length()) append('\n').append(ajouts.getJSONObject(i).getString("text"))
                    }
                    if (!modifie && res.optInt("active", -1) >= 0) {
                        val posts = res.getJSONArray("posts")
                        for (i in 0 until posts.length()) {
                            val p = posts.getJSONObject(i)
                            if (p.getInt("id") == res.getInt("active") && texte != p.getString("text"))
                                champ = champ.copy(text = p.getString("text"))
                        }
                    }
                    if (op == "write" && texte == req.optString("text")) {
                        modifie = false
                        stock.edit().remove(cleBrouillon).apply()
                    }
                }
            }
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) {
            erreur = when ((e as? Rejet)?.status) {
                409 -> {
                    disparu = true
                    page = null
                    partageTexte("Cette invitation est déjà utilisée. Demande un nouveau lien au propriétaire.",
                        "This invitation has already been used. Ask the owner for a new link.")
                }
                404 -> {
                    disparu = true
                    page = null
                    memoriser(null)
                    partageTexte("Lien invalide ou partage arrêté.", "Invalid link or sharing stopped.")
                }
                403 -> partageTexte("Retire les mots de passe avant de partager.", "Remove passwords before sharing.")
                412 -> partageTexte("Le texte a changé. Sélectionne-le à nouveau.", "Text changed. Select it again.")
                410 -> partageTexte("Note originale introuvable.", "Original note unavailable.")
                400,413 -> partageTexte("Vérifie le nom et la longueur du texte.", "Check your name and text length.")
                else -> partageTexte("Échec de la demande. Réessaie.", "Request failed. Try again.")
            }
        } finally { occupe = false; bloquer(false) }
    }
    LaunchedEffect(dest, Partages.nomSynchro) {
        Synchro.maintenant()
        if (lien != null && nom.isNotBlank()) agir("read")
        var tours = 0
        while (lien != null && !disparu) {
            delay(1000)
            if (modifie && page != null && !confirmer) {
                agir("write")
                if (erreur.isNotEmpty()) delay(5000)
                tours = 0
            } else if (++tours >= 6 && page != null && !confirmer) {
                agir("read")
                tours = 0
            }
        }
    }
    @Composable fun bouton(fr: String, en: String, action: suspend () -> Unit) {
        Button(enabled = !occupe && nom.isNotBlank(), onClick = { scope.launch { action() } }) {
            Text(partageTexte(fr, en))
        }
    }
    fun quitter(liste: Boolean, original: String? = null) {
        scope.launch {
            if (modifie && page != null && erreur.isEmpty()) agir("write")
            if (!modifie || erreur.isNotEmpty() || disparu) {
                if (liste) Partages.liste() else Partages.destination = null
                original?.let { Depot.ouvrir(it) }
            }
        }
    }
    if (confirmer && page?.optBoolean("mine") == true) {
        AlertDialog(onDismissRequest = { confirmer = false },
            title = { Text(partageTexte("Arrêter le partage ?", "Stop sharing?")) },
            text = { Text(partageTexte("Le lien, la copie et les contributions seront supprimés. La note originale sera conservée.",
                "The link, copy and contributions will be deleted. The original note will be kept.")) },
            confirmButton = {
                TextButton(onClick = { confirmer = false; scope.launch { agir("revoke") } }) {
                    Text(partageTexte("Arrêter le partage", "Stop sharing"), color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { confirmer = false }) { Text(partageTexte("Annuler", "Cancel")) } })
    }
    val flou = rememberHazeState()
    val liste = dest == Destination()
    val marge = if (liste) 14.dp else 18.dp
    val retour = { if (!occupe) quitter(dest.invite != null) }
    BackHandler(onBack = retour)
    Box(Modifier.fillMaxSize().systemBarsPadding().imePadding()) {
        Box(Modifier.fillMaxSize().sourceFlou(flou, FLOU_FOND, z = 0f).background(P.fond))
        CompositionLocalProvider(LocalFlou provides flou) {
            Scaffold(
                containerColor = androidx.compose.ui.graphics.Color.Transparent,
                contentWindowInsets = WindowInsets(0),
                topBar = {
                    BarreHaut(
                        navigationIcon = {
                            IconeBouton(Icones.retour, t("Retour"), P.iconeBarre, taille = 26.dp, onClick = retour)
                        },
                        title = {
                            Text(partageTexte("Notes partagées", "Shared notes"), fontWeight = FontWeight.Bold,
                                fontSize = 22.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        },
                    )
                },
                bottomBar = { BarreScore() },
            ) { barres ->
                // Seul le pied de page laisse défiler le contenu derrière lui.
                Column(
                    Modifier.fillMaxSize().padding(top = barres.calculateTopPadding())
                        .background(if (liste) P.fil else P.fond).sourceFlou(flou, FLOU_LISTE)
                        .verticalScroll(rememberScrollState())
                        .padding(start = marge, end = marge, top = 14.dp, bottom = barres.calculateBottomPadding() + 32.dp),
                ) {
                    if (page?.optBoolean("mine") == true) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            ActionPartage(partageTexte("Inviter", "Invite"), !occupe, partager = true) {
                                scope.launch { agir("invite") }
                            }
                            ActionPartage(partageTexte("Arrêter le partage", "Stop sharing"), !occupe,
                                droite = true, danger = true) { confirmer = true }
                        }
                        val places = page!!.getInt("seats")
                        val prises = page!!.getInt("used")
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically) {
                            Text("$prises / $places " + if (places == 1) partageTexte("place occupée", "seat used") else partageTexte("places occupées", "seats used"),
                                style = MaterialTheme.typography.bodySmall, color = P.textePale)
                            if (prises < places) ActionPartage(partageTexte("+ Nouvelle place", "+ New seat"), !occupe, droite = true) {
                                scope.launch { agir("invite", nouvelle = true) }
                            }
                        }
                        HorizontalDivider(Modifier.padding(top = 12.dp, bottom = 16.dp), color = P.traitFin)
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        if (erreur.isNotEmpty()) Text(erreur, color = P.texte)
                        if (disparu) return@Column
                        if (liste) {
                            if (liens.isEmpty()) Text(partageTexte("Partage une note depuis son menu « … ».", "Share a note from its “…” menu."), color = P.texte)
                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                liens.forEach { item ->
                                    val source = Depot.note(item.source)
                                    val corps = Partages.apercus[item.invite].orEmpty()
                                    val apercu = remember(item.invite, item.titre, corps) { Note.nouvelle(item.titre, corps) }
                                    val auteur = if (item.source.isEmpty()) item.nom else partageTexte("moi", "me")
                                    CarteNote(source ?: apercu, partage = partageTexte("Partagée par ", "Shared by ") + auteur,
                                        dateVisible = source != null) { Partages.destination = Destination(invite = item.invite) }
                                }
                            }
                        } else if (page == null && lien != null && Partages.nomSynchro.isNotBlank() && erreur.isEmpty()) {
                            LinearProgressIndicator(modifier = Modifier.fillMaxWidth(), color = P.accent)
                        } else if (page == null) {
                            if (Partages.nomSynchro.isBlank() || erreur.isNotEmpty()) OutlinedTextField(nom, { if (it.length <= 40) nom = it }, singleLine = true,
                                label = { Text(partageTexte("Ton nom", "Your name")) })
                            if (dest.note != null) {
                                Text(dest.note.titreAffiche, color = P.texteFort, style = MaterialTheme.typography.headlineSmall)
                                Text(partageTexte("Le titre et le texte seront copiés sur calepinnote.net. Une place par lien, attribuée à la première personne qui l’ouvre. Les photos restent privées.",
                                    "The title and text will be copied to calepinnote.net. Each link admits the first person who opens it. Photos stay private."), color = P.texte)
                                bouton("Visionner", "View") { agir("create", "read") }
                                bouton("Collaborer · ajouter sans effacer", "Collaborate · add without deleting") { agir("create", "write") }
                            } else bouton("Ouvrir la note", "Open note") { agir("read") }
                        } else page?.let { n ->
                            val mine = n.getBoolean("mine")
                            if (mine && lien != null && Depot.note(lien.source) != null)
                                ActionPartage(partageTexte("Original privé", "Private original"), !occupe) {
                                    quitter(false, lien.source)
                                }
                            val contributions = n.getJSONArray("posts")
                            val posts = List(contributions.length()) { contributions.getJSONObject(it) }
                            Text(n.getString("title"), style = MaterialTheme.typography.headlineMedium, color = P.texteFort)
                            Text("● " + n.getString("name") + partageTexte(" · propriétaire", " · owner"), color = encre(0))
                            posts.distinctBy { it.getInt("color") }.filter { it.getInt("color") > 0 }.forEach {
                                Text("● " + it.getString("name"), color = encre(it.getInt("color")))
                            }
                            HorizontalDivider(color = P.traitFin)
                            val actif = posts.indexOfFirst { it.getInt("id") == n.optInt("active", -1) }
                            val avant = if (actif < 0) posts.size else actif
                            val taches = buildList {
                                fun ajouter(post: Int, couleur: Int, texte: String) {
                                    Analyse.taches(texte).forEach { add(Triple(post, couleur, it)) }
                                }
                                ajouter(0, 0, n.getString("body"))
                                posts.forEachIndexed { i, p ->
                                    ajouter(p.getInt("id"), p.getInt("color"), if (i == actif) texte else p.getString("text"))
                                }
                                if (actif < 0) ajouter(-1, if (mine) 0 else 1, texte)
                            }
                            if (taches.isNotEmpty()) {
                                val faites = taches.count { it.third.faite }
                                Segments {
                                    Segment(Icones.carnet, "Note", !enTaches) { enTaches = false }
                                    Segment(Icones.taches, partageTexte("Tâches ", "Tasks ") + "$faites/${taches.size}", enTaches) { enTaches = true }
                                }
                                if (enTaches) {
                                    taches.forEach { (post, couleur, tache) ->
                                        Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                                            Spacer(Modifier.width(2.dp).fillMaxHeight().background(encre(couleur)))
                                            ContenuTache(tache, !modifie && !occupe && post >= 0 && (mine || n.getString("mode") == "write")) {
                                                scope.launch { agir("task", id = post, tache = tache) }
                                            }
                                        }
                                    }
                                    return@let
                                }
                            }
                            val style = MaterialTheme.typography.bodyLarge
                            Column(Modifier.fillMaxWidth()) {
                                @Composable fun bloc(id: Int, contenu: String, couleur: Int) {
                                    if (!mine) {
                                        Text(contenu, color = encre(couleur), style = style)
                                        return
                                    }
                                    var valeur by remember(id, contenu) { mutableStateOf(TextFieldValue(contenu)) }
                                    BasicTextField(valeur, { valeur = it }, readOnly = true,
                                        textStyle = style.copy(color = encre(couleur)),
                                        modifier = Modifier.fillMaxWidth().appendTextContextMenuComponents {
                                            val plage = valeur.selection
                                            if (!plage.collapsed) item("erase", partageTexte("Effacer", "Erase")) {
                                                close()
                                                val apres = contenu.removeRange(plage.min, plage.max)
                                                scope.launch {
                                                    while (occupe) delay(50)
                                                    agir("erase", id = id, suppression = contenu to apres)
                                                }
                                            }
                                        })
                                }
                                bloc(0, n.getString("body"), 0)
                                posts.take(avant).forEach { bloc(it.getInt("id"), it.getString("text"), it.getInt("color")) }
                                if (mine || n.getString("mode") == "write") {
                                    val couleur = encre(posts.getOrNull(actif)?.getInt("color") ?: if (mine) 0 else
                                        1 + posts.map { it.getInt("color") }.filter { it != 0 }.distinct().size)
                                    Box {
                                        if (texte.isEmpty()) Text(partageTexte("Écris ici…", "Write here…"), color = P.textePale, style = style)
                                        ChampNote(champ, TailleTexte.de(lien?.source.orEmpty()), couleur,
                                            Modifier.fillMaxWidth().heightIn(min = if (actif < 0 || actif == posts.lastIndex) 320.dp else 24.dp)) { v ->
                                            if (v.text.length <= 4000) {
                                                if (texte != v.text) {
                                                    modifie = true
                                                    stock.edit().putString(cleBrouillon,
                                                        JSONObject().put("session", session).put("text", v.text).toString()).apply()
                                                }
                                                champ = v
                                            }
                                        }
                                    }
                                } else Text(partageTexte("Lecture seule", "Read only"), color = P.textePale)
                                posts.drop(avant + 1).forEach { bloc(it.getInt("id"), it.getString("text"), it.getInt("color")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Align visible content to the note margins while keeping a full touch target. */
@Composable
private fun ActionPartage(libelle: String, actif: Boolean, droite: Boolean = false,
                          partager: Boolean = false, danger: Boolean = false, action: () -> Unit) {
    val couleur = if (danger) MaterialTheme.colorScheme.error else P.accent
    Row(Modifier.clickable(enabled = actif, role = Role.Button, onClick = action)
        .sizeIn(minWidth = 48.dp, minHeight = 48.dp),
        horizontalArrangement = if (droite) Arrangement.End else Arrangement.Start,
        verticalAlignment = Alignment.CenterVertically) {
        if (partager) {
            Icon(Icones.partager, null, tint = couleur, modifier = Modifier.size(17.dp))
            Spacer(Modifier.width(6.dp))
        }
        Text(libelle, color = couleur, style = MaterialTheme.typography.labelLarge)
    }
}
