package ca.calepin

import ca.calepin.ui.Partages
import android.content.Context
import android.net.wifi.WifiManager
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.File
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import java.net.URLEncoder
import java.time.LocalTime
import java.util.Base64
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/**
 * Sync between devices with a code: no account, no password, no server
 * (port of the desktop's src/sync.rs, same wire format).
 *
 * Each device running Calepin:
 * - serves what changed on it (`GET /v1/<vault id>/changes?since=<rev>`,
 *   and `/v1/<vault id>/hello`), every record sealed with the vault key;
 * - announces itself on the local network (UDP broadcast on 47900) with a
 *   beacon derived from the vault, and listens for the others;
 * - pulls from every peer it knows: the ones heard on the network plus the
 *   addresses typed by hand (Tailscale name, IP).
 * Per peer, the last revision pulled is kept (`sync_cursor:<device>`).
 * Conflicts: last write wins on `modified`.
 */
object Synchro {
    const val PORT_BALISE = 47900
    const val PORT_SERVICE = 47910
    private const val PAGE = 200
    private const val PAGE_OCTETS = 8 shl 20
    private const val META_CODE = "sync_code"
    private const val META_PAIRS = "sync_peers"

    // ------------------------------------------------------------ settings

    fun coffre(m: Magasin): Coffre? = m.meta(META_CODE)?.takeIf { it.isNotEmpty() }?.let { runCatching { Coffre.lire(it) }.getOrNull() }

    fun rejoindre(m: Magasin, c: Coffre) = m.ecrireMeta(META_CODE, c.code())
    fun quitter(m: Magasin) = m.ecrireMeta(META_CODE, "")

    /** This device's id (random, made once): 12 hex chars as the desktop's. */
    fun idAppareil(m: Magasin): String {
        m.meta("device_id")?.takeIf { it.isNotEmpty() }?.let { return it }
        val d = UUID.randomUUID().toString().replace("-", "").take(12)
        m.ecrireMeta("device_id", d)
        return d
    }

    /** Addresses typed by hand (`host` or `host:port`). */
    fun pairsManuels(m: Magasin): List<String> =
        (m.meta(META_PAIRS) ?: "").split(',', ' ', '\n').map { it.trim() }.filter { it.isNotEmpty() }

    fun ecrirePairs(m: Magasin, pairs: List<String>) = m.ecrireMeta(META_PAIRS, pairs.joinToString(","))

    // ------------------------------------------------------------ serving

    /** The records written here after [depuis], sealed, one page; and whether more remain. */
    fun changements(m: Magasin, c: Coffre, depuis: Long): Pair<JSONArray, Boolean> {
        val tous = ArrayList<Pair<Long, JSONObject>>()
        for ((r, n) in m.notesDepuisRev(depuis, PAGE)) tous.add(r to JSONObject().put("kind", "note").put("note", Json.note(n)))
        for ((r, i) in m.imagesDepuisRev(depuis, PAGE)) {
            val png = if (i.deleted) "" else runCatching { Base64.getEncoder().encodeToString(m.cheminOriginal(i.id).readBytes()) }.getOrDefault("")
            tous.add(r to JSONObject().put("kind", "image").put("info", Json.image(i)).put("png", png))
        }
        tous.sortBy { it.first }
        val plein = tous.size >= PAGE
        val out = JSONArray()
        var octets = 0
        for ((rev, p) in tous.take(PAGE)) {
            val blob = c.sceller(p.toString().toByteArray(Charsets.UTF_8))
            octets += blob.length
            out.put(JSONObject().put("rev", rev).put("blob", blob))
            if (octets > PAGE_OCTETS) return out to true
        }
        return out to plein
    }

    private fun repondre(s: Socket, code: Int, corps: JSONObject) {
        val b = corps.toString().toByteArray(Charsets.UTF_8)
        val raison = when (code) { 200 -> "OK"; 404 -> "Not Found"; else -> "Internal Server Error" }
        val tete = "HTTP/1.1 $code $raison\r\nContent-Type: application/json\r\nContent-Length: ${b.size}\r\nConnection: close\r\n\r\n"
        s.getOutputStream().apply {
            write(tete.toByteArray(Charsets.US_ASCII))
            write(b)
            flush()
        }
    }

    /** Reads the request line and headers; returns the request target ("/v1/…?since=…"). */
    private fun lireRequete(s: Socket): String? {
        val entree = BufferedInputStream(s.getInputStream())
        val sb = StringBuilder()
        while (sb.length < 16384) {
            val c = entree.read()
            if (c < 0) break
            sb.append(c.toChar())
            if (sb.endsWith("\r\n\r\n") || sb.endsWith("\n\n")) break
        }
        val premiere = sb.lineSequence().firstOrNull() ?: return null
        val parts = premiere.trim().split(' ')
        return if (parts.size >= 2 && parts[0] == "GET") parts[1] else null
    }

    private fun servir(m: Magasin, s: Socket) {
        s.use {
            it.soTimeout = 15000
            val url = lireRequete(it) ?: return
            val chemin = url.substringBefore('?')
            val requete = url.substringAfter('?', "")
            val c = coffre(m) ?: return repondre(it, 404, JSONObject().put("error", "no vault"))
            val prefixe = "/v1/${c.idCoffre()}/"
            when (if (chemin.startsWith(prefixe)) chemin.substring(prefixe.length) else null) {
                "hello" -> repondre(it, 200, JSONObject().put("device", idAppareil(m))
                    .put("shares", runCatching { Partages.instantane(m.contexteApp, c) }.getOrNull()))
                "changes" -> {
                    val depuis = requete.split('&').firstNotNullOfOrNull { kv -> kv.removePrefix("since=").takeIf { kv.startsWith("since=") } }?.toLongOrNull() ?: 0L
                    try {
                        val (recs, plus) = changements(m, c, depuis)
                        repondre(it, 200, JSONObject().put("device", idAppareil(m)).put("records", recs).put("more", plus))
                    } catch (e: Exception) {
                        repondre(it, 500, JSONObject().put("error", e.toString()))
                    }
                }
                else -> repondre(it, 404, JSONObject().put("error", "not found"))
            }
        }
    }

    /** Serves this device's changes on the first free port from 47910; returns it (0 if none). */
    private fun lancerServeur(m: Magasin): Int {
        for (p in PORT_SERVICE until PORT_SERVICE + 10) {
            val serveur = runCatching {
                ServerSocket().apply {
                    reuseAddress = true
                    bind(InetSocketAddress("0.0.0.0", p))
                }
            }.getOrNull() ?: continue
            thread(isDaemon = true, name = "calepin-serveur") {
                while (true) {
                    val s = runCatching { serveur.accept() }.getOrNull() ?: break
                    thread(isDaemon = true) { runCatching { servir(m, s) } }
                }
            }
            return p
        }
        return 0
    }

    // ------------------------------------------------------------ pulling

    private fun obtenir(url: String): JSONObject {
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = 4000
        c.readTimeout = 60000
        try {
            if (c.responseCode != 200) throw java.io.IOException("HTTP ${c.responseCode}")
            return JSONObject(c.inputStream.readBytes().toString(Charsets.UTF_8))
        } finally {
            c.disconnect()
        }
    }

    private fun envoyer(url: String, corps: JSONObject, delai: Int = 60000) {
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = minOf(4000, delai)
        c.readTimeout = delai
        c.instanceFollowRedirects = false
        c.requestMethod = "POST"
        c.doOutput = true
        c.setRequestProperty("Content-Type", "application/json")
        try {
            c.outputStream.use { it.write(corps.toString().toByteArray(Charsets.UTF_8)) }
            if (c.responseCode != 200) throw java.io.IOException("HTTP ${c.responseCode}")
            c.inputStream.readBytes()
        } finally {
            c.disconnect()
        }
    }

    /**
     * Leaves a peer (the Calepin server) what changed here since the last
     * push: the phone sleeps and sits behind a NAT, the server can't come
     * and pull from it.
     */
    private fun pousserVers(m: Magasin, c: Coffre, base: String, appareil: String) {
        val cle = "sync_pushed:$appareil"
        var depuis = m.meta(cle)?.toLongOrNull() ?: 0L
        while (true) {
            val (recs, plus) = changements(m, c, depuis)
            if (recs.length() == 0) break
            envoyer("$base/push", JSONObject().put("device", idAppareil(m)).put("records", recs))
            depuis = recs.getJSONObject(recs.length() - 1).getLong("rev")
            m.ecrireMeta(cle, depuis.toString())
            if (!plus) break
        }
    }

    /** Pulls everything new from one peer, then pushes ours; returns the number of changes applied. */
    fun tirerDe(m: Magasin, c: Coffre, adresse: String, moi: String): Int {
        val base = "${Coffre.url(adresse)}/v1/${c.idCoffre()}"
        val bonjour = obtenir("$base/hello")
        val appareil = bonjour.optString("device", "")
        if (appareil.isEmpty() || appareil == moi) return 0
        if (bonjour.has("shares")) runCatching {
            val retour = Partages.recevoir(m.contexteApp, c, bonjour.getString("shares"))
            if (retour != null && bonjour.optBoolean("push"))
                envoyer("$base/shares", JSONObject().put("blob", retour))
        }
        val cleCurseur = "sync_cursor:$appareil"
        var depuis = m.meta(cleCurseur)?.toLongOrNull() ?: 0L
        var appliques = 0
        while (true) {
            val rep = obtenir("$base/changes?since=" + URLEncoder.encode(depuis.toString(), "UTF-8"))
            val recs = rep.optJSONArray("records") ?: JSONArray()
            for (k in 0 until recs.length()) {
                val r = recs.getJSONObject(k)
                depuis = maxOf(depuis, r.getLong("rev"))
                val p = runCatching { JSONObject(c.ouvrir(r.getString("blob")).toString(Charsets.UTF_8)) }.getOrNull() ?: continue
                val ok = runCatching {
                    when (p.optString("kind")) {
                        "note" -> m.fusionnerNote(Json.note(p.getJSONObject("note")))
                        "image" -> {
                            val png = p.optString("png", "")
                            m.appliquerImage(Json.image(p.getJSONObject("info")), if (png.isEmpty()) null else Base64.getDecoder().decode(png))
                        }
                        else -> false
                    }
                }.getOrDefault(false)
                if (ok) appliques++
            }
            m.ecrireMeta(cleCurseur, depuis.toString())
            if (recs.length() == 0 || !rep.optBoolean("more", false)) break
        }
        if (bonjour.optBoolean("push", false)) pousserVers(m, c, base, appareil)
        // Optional extension. A failed assistant request must not block note sync.
        if (bonjour.optBoolean("assistant")) {
            runCatching {
                val cle = "ai_cursor:${c.idCoffre()}:$appareil"
                val curseur = m.meta(cle)?.toLongOrNull() ?: 0L
                val blob = obtenir("$base/assistant?since=$curseur").getString("blob")
                val page = Assistant.ouvrirPage(c, blob, appareil, curseur)
                val items = page.getJSONArray("items")
                var changements = 0
                for (i in 0 until items.length()) {
                    if (m.recevoirAnalyse(items.getJSONObject(i))) changements++
                }
                if (page.getLong("cursor") > curseur) {
                    m.ecrireMeta(cle, page.getLong("cursor").toString())
                    relance.set(true)
                }
                if (changements > 0) {
                    android.util.Log.i("CalepinAssistant", "Analyses reçues : $changements")
                    appliques += changements
                }
            }
        }
        return appliques
    }

    /** Pairs with the server at [adresse] using its 6-digit code: gets the vault, keeps the address. */
    fun jumeler(m: Magasin, adresse: String, code: String) {
        val chiffres = code.filter { it.isDigit() }
        val c = URL("${Coffre.url(adresse)}/v1/jumeler").openConnection() as HttpURLConnection
        c.connectTimeout = 6000
        c.readTimeout = 15000
        c.requestMethod = "POST"
        c.doOutput = true
        c.setRequestProperty("Content-Type", "application/json")
        val rep = try {
            c.outputStream.use { it.write(JSONObject().put("code", chiffres).toString().toByteArray(Charsets.UTF_8)) }
            val ok = c.responseCode == 200
            val corps = (if (ok) c.inputStream else c.errorStream)?.readBytes()?.toString(Charsets.UTF_8) ?: "{}"
            val j = runCatching { JSONObject(corps) }.getOrDefault(JSONObject())
            if (!ok) throw java.io.IOException(j.optString("texte", "refusé (HTTP ${c.responseCode})"))
            j
        } catch (e: java.io.IOException) {
            throw java.io.IOException(e.message ?: "serveur injoignable")
        } finally {
            c.disconnect()
        }
        rejoindre(m, Coffre.lire(rep.getString("coffre")))
        ecrirePairs(m, listOf(adresse))
    }

    data class Rapport(val pairs: Int, val joints: Int, val appliques: Int)

    /** One round over the peers heard plus the hand-typed ones. */
    fun tour(m: Magasin, trouves: List<String>): Rapport {
        val c = coffre(m) ?: throw IllegalStateException("pas de synchro configurée")
        val moi = idAppareil(m)
        val adresses = (trouves + pairsManuels(m)).distinct()
        var joints = 0
        var appliques = 0
        for (a in adresses) {
            runCatching { tirerDe(m, c, a, moi) }.onSuccess {
                joints++
                appliques += it
            }
        }
        return Rapport(adresses.size, joints, appliques)
    }

    // ------------------------------------------------------------ the node

    /** "", "searching", "ok <reached> <peers> <HH:MM>" or "err <message>" (as the desktop). */
    @Volatile var etat: String = ""
        private set
    /** Devices heard on the network right now: device id → (address, last heard). */
    private val pairs = HashMap<String, Pair<String, Long>>()
    private val relance = AtomicBoolean(true)
    private val demarre = AtomicBoolean(false)
    private var port = 0
    val appliquesTotal = AtomicInteger(0)
    private var verrouMulti: WifiManager.MulticastLock? = null
    private var appContexte: Context? = null

    fun proches(): Int = synchronized(pairs) { pairs.size }

    private fun diffusions(): List<InetAddress> {
        val out = mutableListOf(InetAddress.getByName("255.255.255.255"))
        // The Wi-Fi subnet's own broadcast address: some phones drop 255.255.255.255.
        runCatching {
            @Suppress("DEPRECATION")
            val dhcp = (appContexte?.applicationContext?.getSystemService(Context.WIFI_SERVICE) as? WifiManager)?.dhcpInfo
            if (dhcp != null && dhcp.ipAddress != 0) {
                val b = (dhcp.ipAddress and dhcp.netmask) or dhcp.netmask.inv()
                out.add(InetAddress.getByAddress(ByteArray(4) { k -> (b shr (k * 8)).toByte() }))
            }
        }
        return out
    }

    private fun envoyerBalise(m: Magasin, change: Boolean) {
        val c = coffre(m) ?: return
        val msg = JSONObject().put("c", "calepin1").put("b", c.idBalise()).put("d", idAppareil(m)).put("p", port).put("ch", change)
            .toString().toByteArray(Charsets.UTF_8)
        runCatching {
            DatagramSocket().use { s ->
                s.broadcast = true
                for (a in diffusions()) runCatching { s.send(DatagramPacket(msg, msg.size, a, PORT_BALISE)) }
            }
        }
    }

    /** Starts serving, announcing and pulling (background threads); [applique] runs after changes arrive. */
    fun demarrer(contexte: Context, m: Magasin, applique: () -> Unit) {
        if (!demarre.compareAndSet(false, true)) return
        appContexte = contexte.applicationContext
        runCatching {
            val wifi = contexte.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
            verrouMulti = wifi.createMulticastLock("calepin").apply { setReferenceCounted(false); acquire() }
        }
        port = lancerServeur(m)

        // Listen for the others' beacons.
        thread(isDaemon = true, name = "calepin-balises") {
            val s = runCatching {
                DatagramSocket(null).apply {
                    reuseAddress = true
                    broadcast = true
                    bind(InetSocketAddress(PORT_BALISE))
                }
            }.getOrNull() ?: return@thread
            val buf = ByteArray(1024)
            while (true) {
                val p = DatagramPacket(buf, buf.size)
                if (runCatching { s.receive(p) }.isFailure) break
                runCatching {
                    val b = JSONObject(String(p.data, 0, p.length, Charsets.UTF_8))
                    val c = coffre(m) ?: return@runCatching
                    val d = b.getString("d")
                    if (b.optString("c") != "calepin1" || b.optString("b") != c.idBalise() || d == idAppareil(m)) return@runCatching
                    val hote = p.address.hostAddress ?: return@runCatching
                    val adresse = if (hote.contains(':')) "[$hote]:${b.getInt("p")}" else "$hote:${b.getInt("p")}"
                    val nouveau = synchronized(pairs) {
                        val n = !pairs.containsKey(d)
                        pairs[d] = adresse to System.currentTimeMillis()
                        n
                    }
                    if (nouveau || b.optBoolean("ch", false)) relance.set(true)
                }
            }
        }

        // Announce every 10 s, pull every 20 s or when asked.
        thread(isDaemon = true, name = "calepin-synchro") {
            var derniereBalise = 0L
            var dernierTour = 0L
            while (true) {
                Thread.sleep(500)
                if (coffre(m) == null) {
                    etat = ""
                    continue
                }
                val maintenant = System.currentTimeMillis()
                if (maintenant - derniereBalise > 10_000) {
                    envoyerBalise(m, false)
                    derniereBalise = maintenant
                }
                val trouves = synchronized(pairs) {
                    pairs.entries.removeAll { maintenant - it.value.second > 60_000 }
                    pairs.values.map { it.first }
                }
                if (!relance.getAndSet(false) && maintenant - dernierTour < 20_000) continue
                dernierTour = maintenant
                etat = try {
                    val r = tour(m, trouves)
                    if (r.appliques > 0) {
                        appliquesTotal.addAndGet(r.appliques)
                        applique()
                    }
                    if (r.pairs == 0) "searching" else "ok ${r.joints} ${r.pairs} %02d:%02d".format(LocalTime.now().hour, LocalTime.now().minute)
                } catch (e: Exception) {
                    "err ${e.message}"
                }
            }
        }
    }

    /** Give the relay the sealed registry before the share sheet can suspend us.
     * The normal round retries, including when the server is offline or an older peer. */
    fun publierPartages(m: Magasin) {
        val c = coffre(m) ?: return
        maintenant()
        change(m)
        val adresse = pairsManuels(m).firstOrNull() ?: return
        runCatching {
            val base = "${Coffre.url(adresse)}/v1/${c.idCoffre()}"
            val blob = Partages.instantane(m.contexteApp, c)
            envoyer("$base/shares", JSONObject().put("blob", blob), 1200)
        }
    }

    /** Something changed here: tell the others right away. */
    fun change(m: Magasin) {
        thread(isDaemon = true) { envoyerBalise(m, true) }
    }

    fun maintenant() = relance.set(true)

    fun portServi() = port
}

/**
 * Export and import (the desktop's `export` / `import_export`): a .zip with
 * `calepin-export.json` ({"calepin_export":1,"notes":[…],"images":[…]}) and
 * the original pictures as `images/<id>.png`. Newer wins, nothing duplicated.
 */
object Echange {
    fun exporter(m: Magasin, sortie: java.io.OutputStream): Int {
        val notes = m.notes() + m.corbeille()
        val images = m.toutesImages()
        java.util.zip.ZipOutputStream(sortie).use { z ->
            for (i in images) {
                val f: File = m.cheminOriginal(i.id)
                if (!f.isFile) continue
                z.putNextEntry(java.util.zip.ZipEntry("images/${i.id}.png"))
                f.inputStream().use { it.copyTo(z) }
                z.closeEntry()
            }
            val json = JSONObject()
                .put("calepin_export", 1)
                .put("notes", JSONArray().also { a -> notes.forEach { a.put(Json.note(it)) } })
                .put("images", JSONArray().also { a -> images.forEach { a.put(Json.image(it)) } })
            z.putNextEntry(java.util.zip.ZipEntry("calepin-export.json"))
            z.write(json.toString(2).toByteArray(Charsets.UTF_8))
            z.closeEntry()
        }
        return notes.size
    }

    /** Reads a Calepin export .zip: (notes applied, notes skipped). */
    fun importer(m: Magasin, entree: java.io.InputStream): Pair<Int, Int> {
        var json: ByteArray? = null
        val images = HashMap<String, ByteArray>()
        java.util.zip.ZipInputStream(entree).use { z ->
            while (true) {
                val e = z.nextEntry ?: break
                val nom = e.name.substringAfterLast('/')
                when {
                    e.name.endsWith("calepin-export.json") -> json = z.readBytes()
                    e.name.contains("images/") && nom.endsWith(".png") -> images[nom.removeSuffix(".png")] = z.readBytes()
                }
            }
        }
        val o = JSONObject((json ?: throw IllegalArgumentException("calepin-export.json absent")).toString(Charsets.UTF_8))
        var appliquees = 0
        var sautees = 0
        val notes = o.optJSONArray("notes") ?: JSONArray()
        for (k in 0 until notes.length()) {
            if (m.fusionnerNote(Json.note(notes.getJSONObject(k)))) appliquees++ else sautees++
        }
        val imgs = o.optJSONArray("images") ?: JSONArray()
        for (k in 0 until imgs.length()) {
            val i = Json.image(imgs.getJSONObject(k))
            runCatching { m.appliquerImage(i, images[i.id]) }
        }
        return appliquees to sautees
    }
}
