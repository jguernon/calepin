package ca.calepin

import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/**
 * The desktop's `Note`, `ImageInfo` and `Stroke` (src/store.rs), and their
 * JSON exactly as serde writes them: the sync payloads and the export
 * file are read and written by both apps.
 */
data class Note(
    val id: String,
    val title: String = "",
    val body: String = "",
    /** Folder path, "/"-separated ("" = no folder). */
    val folder: String = "",
    val created: Long,
    val modified: Long,
    val deleted: Boolean = false,
    /** Emptied from the trash: a tombstone (no text) so other devices drop it too. */
    val purged: Boolean = false,
    val pinned: Boolean = false,
    /** Where an imported note came from, so a second import updates instead of duplicating. */
    val source: String = "",
    /** Confirmed passwords (fingerprints): hidden until touched. */
    val secretsYes: List<String> = emptyList(),
    /** "Not a password": never asked again. */
    val secretsNo: List<String> = emptyList(),
) {
    val titreAffiche: String get() = Analyse.titreAffiche(title, body)

    companion object {
        fun nouvelle(titre: String = "", corps: String = "", dossier: String = ""): Note {
            val t = System.currentTimeMillis()
            return Note(UUID.randomUUID().toString(), titre, corps, dossier, t, t)
        }
    }
}

/** A pen stroke drawn over a picture, in image pixels. [color] is RGBA. */
data class Stroke(val color: Long, val width: Float, val highlighter: Boolean, val points: List<Pair<Float, Float>>)

data class ImageInfo(
    val id: String,
    val noteId: String,
    val created: Long,
    val modified: Long,
    val deleted: Boolean = false,
    val strokes: List<Stroke> = emptyList(),
    /** Words attached to the photo, to find it again. */
    val words: List<String> = emptyList(),
)

/** serde JSON (same field names and defaults as the desktop). */
object Json {
    private fun liste(a: JSONArray?): List<String> =
        if (a == null) emptyList() else List(a.length()) { a.optString(it) }

    fun note(n: Note): JSONObject = JSONObject()
        .put("id", n.id).put("title", n.title).put("body", n.body).put("folder", n.folder)
        .put("created", n.created).put("modified", n.modified)
        .put("deleted", n.deleted).put("purged", n.purged).put("pinned", n.pinned)
        .put("source", n.source)
        .put("secrets", JSONObject().put("yes", JSONArray(n.secretsYes)).put("no", JSONArray(n.secretsNo)))

    fun note(o: JSONObject): Note {
        val s = o.optJSONObject("secrets")
        return Note(
            id = o.getString("id"),
            title = o.optString("title", ""),
            body = o.optString("body", ""),
            folder = o.optString("folder", ""),
            created = o.getLong("created"),
            modified = o.getLong("modified"),
            deleted = o.optBoolean("deleted", false),
            purged = o.optBoolean("purged", false),
            pinned = o.optBoolean("pinned", false),
            source = o.optString("source", ""),
            secretsYes = liste(s?.optJSONArray("yes")),
            secretsNo = liste(s?.optJSONArray("no")),
        )
    }

    fun stroke(s: Stroke): JSONObject = JSONObject()
        .put("color", s.color).put("width", s.width.toDouble()).put("highlighter", s.highlighter)
        .put("points", JSONArray().also { a -> s.points.forEach { (x, y) -> a.put(JSONArray().put(x.toDouble()).put(y.toDouble())) } })

    fun stroke(o: JSONObject): Stroke {
        val pts = o.optJSONArray("points") ?: JSONArray()
        return Stroke(
            o.getLong("color"), o.getDouble("width").toFloat(), o.optBoolean("highlighter", false),
            List(pts.length()) { val p = pts.getJSONArray(it); p.getDouble(0).toFloat() to p.getDouble(1).toFloat() },
        )
    }

    fun strokes(l: List<Stroke>): JSONArray = JSONArray().also { a -> l.forEach { a.put(stroke(it)) } }
    fun strokes(a: JSONArray?): List<Stroke> = if (a == null) emptyList() else List(a.length()) { stroke(a.getJSONObject(it)) }

    fun image(i: ImageInfo): JSONObject = JSONObject()
        .put("id", i.id).put("note_id", i.noteId).put("created", i.created).put("modified", i.modified)
        .put("deleted", i.deleted).put("strokes", strokes(i.strokes)).put("words", JSONArray(i.words))

    fun image(o: JSONObject): ImageInfo = ImageInfo(
        id = o.getString("id"),
        noteId = o.getString("note_id"),
        created = o.getLong("created"),
        modified = o.getLong("modified"),
        deleted = o.optBoolean("deleted", false),
        strokes = strokes(o.optJSONArray("strokes")),
        words = liste(o.optJSONArray("words")),
    )

    fun mots(a: List<String>): String = JSONArray(a).toString()
    fun mots(s: String): List<String> = runCatching { liste(JSONArray(s)) }.getOrDefault(emptyList())
}
