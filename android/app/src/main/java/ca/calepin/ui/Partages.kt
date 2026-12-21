package ca.calepin.ui

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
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
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Secrets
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
    var destination by mutableStateOf<Destination?>(null)
    internal var liens by mutableStateOf(emptyList<Lien>())
        private set
    var nomSynchro by mutableStateOf("")
        private set

    @Synchronized fun nommer(ctx: Context, nom: String) {
        if (nom == ctx.stock().getString("nom", "")) return
        ctx.stock().edit().putString("nom", nom).putLong("named", System.currentTimeMillis()).apply()
        nomSynchro = nom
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
    Dialog(onDismissRequest = { if (!bloquer) Partages.destination = null }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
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
    var texte by remember { mutableStateOf("") }
    var nonce by remember { mutableStateOf(uuid()) }
    var occupe by remember { mutableStateOf(false) }
    var confirmer by remember { mutableStateOf(false) }
    var disparu by remember { mutableStateOf(false) }

    fun memoriser(l: Lien?) {
        Partages.memoriser(ctx, l, dest.invite)
    }

    suspend fun agir(op: String, mode: String = "", id: Int = 0) {
        if (occupe || nom.isBlank() || disparu) return
        occupe = true
        if (op != "read") bloquer(true)
        try {
            if (op != "read" || page == null) Partages.nommer(ctx, nom.trim())
            val req = JSONObject().put("op", op).put("key", lien?.key)
            if (op != "read") req.put("name", nom.trim())
            when (op) {
                "create", "update" -> {
                    val n = dest.note ?: Depot.note(lien?.source) ?: throw Rejet(410)
                    if (Secrets.detecter(n.body).any { it.genre == Secrets.Genre.MOT_DE_PASSE && Secrets.empreinte(it.valeur) in n.secretsYes }) throw Rejet(403)
                    req.put("title", n.title).put("body", n.body).put("mode", mode)
                }
                "append" -> req.put("nonce", nonce).put("author", auteur).put("text", texte)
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
                "revoke" -> { memoriser(null); Partages.liste() }
                else -> {
                    val actuel = lien!!.copy(nom = res.getString("name"), titre = res.getString("title"))
                    if (page == null || page?.optString("title") != actuel.titre || page?.optString("name") != actuel.nom)
                        memoriser(actuel)
                    page = res
                    if (op == "append" && nonce == req.optString("nonce")) { texte = ""; nonce = uuid() }
                }
            }
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) {
            erreur = when ((e as? Rejet)?.status) {
                404 -> {
                    disparu = true
                    page = null
                    memoriser(null)
                    partageTexte("Lien invalide ou partage arrêté.", "Invalid link or sharing stopped.")
                }
                403 -> partageTexte("Retire les mots de passe avant de partager.", "Remove passwords before sharing.")
                410 -> partageTexte("Note originale introuvable.", "Original note unavailable.")
                400,413 -> partageTexte("Vérifie le nom et la longueur du texte.", "Check your name and text length.")
                else -> partageTexte("Échec de la demande. Réessaie.", "Request failed. Try again.")
            }
        } finally { occupe = false; bloquer(false) }
    }
    LaunchedEffect(dest, Partages.nomSynchro) {
        if (lien != null && nom.isNotBlank()) agir("read")
        while (lien != null && !disparu) {
            delay(6000)
            if (page != null) agir("read")
        }
    }
    @Composable fun bouton(fr: String, en: String, action: suspend () -> Unit) {
        Button(enabled = !occupe && nom.isNotBlank(), onClick = { scope.launch { action() } }) {
            Text(partageTexte(fr, en))
        }
    }
    Column(Modifier.fillMaxSize().background(P.fond).systemBarsPadding().imePadding().padding(horizontal = 18.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            TextButton(onClick = { Partages.liste() }, enabled = !occupe) { Text(partageTexte("Notes partagées", "Shared notes")) }
            TextButton(onClick = { Partages.destination = null }, enabled = !occupe) { Text(partageTexte("Fermer", "Close")) }
        }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (erreur.isNotEmpty()) Text(erreur, color = P.texte)
            if (disparu) return@Column
            if (dest == Destination()) {
                if (liens.isEmpty()) Text(partageTexte("Partage une note depuis son menu « … ».", "Share a note from its “…” menu."), color = P.texte)
                liens.forEach { item ->
                    val by = if (item.source.isEmpty()) item.nom else partageTexte("moi", "me")
                    TextButton(onClick = { Partages.destination = Destination(invite = item.invite) }) {
                        Text(item.titre.ifBlank { partageTexte("Sans titre", "Untitled") } + partageTexte(" · par ", " · by ") + by)
                    }
                }
            } else if (page == null) {
                OutlinedTextField(nom, { if (it.length <= 40) nom = it }, singleLine = true,
                    label = { Text(partageTexte("Ton nom", "Your name")) })
                if (dest.note != null) {
                    Text(dest.note.titreAffiche, color = P.texteFort, style = MaterialTheme.typography.headlineSmall)
                    Text(partageTexte("Le titre et le texte seront copiés sur calepinnote.net. Toute personne ayant le lien pourra les lire. Les photos restent privées.",
                        "The title and text will be copied to calepinnote.net. Anyone with the link can read them. Photos stay private."), color = P.texte)
                    bouton("Visionner", "View") { agir("create", "read") }
                    bouton("Collaborer · ajouter sans effacer", "Collaborate · add without deleting") { agir("create", "write") }
                } else bouton("Ouvrir la note", "Open note") { agir("read") }
            } else page?.let { n ->
                val mine = n.getBoolean("mine")
                val contributions = n.getJSONArray("posts")
                val posts = List(contributions.length()) { contributions.getJSONObject(it) }
                Text(n.getString("title"), style = MaterialTheme.typography.headlineMedium, color = P.texteFort)
                Text("● " + n.getString("name") + partageTexte(" · propriétaire", " · owner"), color = encre(0))
                posts.distinctBy { it.getInt("color") }.filter { it.getInt("color") > 0 }.forEach {
                    Text("● " + it.getString("name"), color = encre(it.getInt("color")))
                }
                HorizontalDivider(color = P.traitFin)
                Text(n.getString("body"), color = encre(0))
                posts.forEach { post ->
                    Text(post.getString("name") + "\n" + post.getString("text"), color = encre(post.getInt("color")))
                    if (mine) bouton("Retirer cet ajout", "Remove contribution") { agir("remove", id = post.getInt("id")) }
                }
                if (mine || n.getString("mode") == "write") {
                    OutlinedTextField(texte, { if (it.length <= 4000) { texte = it; nonce = uuid() } },
                        label = { Text(partageTexte("Ton ajout", "Your contribution")) }, modifier = Modifier.fillMaxWidth())
                    bouton("Ajouter", "Add") { if (texte.isNotBlank()) agir("append") }
                } else Text(partageTexte("Lecture seule", "Read only"), color = P.textePale)
                if (mine) {
                    bouton("Partager le lien", "Share link") { ctx.envoyer(lien!!.invite) }
                    bouton("Actualiser depuis ma note", "Update from my note") { agir("update") }
                    if (confirmer) bouton("Confirmer la suppression de la copie", "Confirm deleting the copy") { agir("revoke") }
                    else bouton("Arrêter le partage", "Stop sharing") { confirmer = true }
                }
            }
        }
    }
}
