package ca.calepin

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID

/**
 * Local storage (port of the desktop's src/store.rs): one SQLite database
 * with the same tables and columns, plus a folder of pictures
 * (`images/<id>.orig.png`, the original, and `images/<id>.png`, with its
 * scribbles burnt in). Every write takes a new local revision (`rev`), which
 * peers use to pull what changed here.
 */
class Magasin(contexte: Context, val dossier: File = File(contexte.filesDir, "calepin")) {
    internal val contexteApp = contexte.applicationContext

    private val aide = object : SQLiteOpenHelper(contexte, File(dossier.also { File(it, "images").mkdirs() }, "calepin.db").path, null, 1) {
        override fun onConfigure(db: SQLiteDatabase) {
            db.enableWriteAheadLogging()
        }

        override fun onCreate(db: SQLiteDatabase) {
            SCHEMA.split(';').map { it.trim() }.filter { it.isNotEmpty() }.forEach { db.execSQL(it) }
        }

        override fun onOpen(db: SQLiteDatabase) {
            db.execSQL("CREATE TABLE IF NOT EXISTS assistant(note_id TEXT PRIMARY KEY, updated INTEGER NOT NULL, resultat TEXT NOT NULL)")
            // Added after the desktop's first release: harmless once present.
            for (s in listOf(
                "ALTER TABLE images ADD COLUMN words TEXT NOT NULL DEFAULT '[]'",
                "ALTER TABLE notes ADD COLUMN archive TEXT NOT NULL DEFAULT ''",
                "ALTER TABLE notes ADD COLUMN rev INTEGER NOT NULL DEFAULT 0",
                "ALTER TABLE images ADD COLUMN rev INTEGER NOT NULL DEFAULT 0",
            )) runCatching { db.execSQL(s) }
        }

        override fun onUpgrade(db: SQLiteDatabase, old: Int, new: Int) {}
    }
    private val db: SQLiteDatabase get() = aide.writableDatabase
    private val verrou = Any()

    // ---- meta

    fun meta(cle: String): String? = db.rawQuery("SELECT value FROM meta WHERE key=?", arrayOf(cle)).use {
        if (it.moveToFirst()) it.getString(0) else null
    }

    fun ecrireMeta(cle: String, valeur: String) {
        // (REPLACE rather than an upsert: Android 8's SQLite predates ON CONFLICT DO UPDATE.)
        db.insertWithOnConflict("meta", null, ContentValues().apply { put("key", cle); put("value", valeur) }, SQLiteDatabase.CONFLICT_REPLACE)
    }

    fun analyse(id: String): JSONObject? =
        db.rawQuery("SELECT resultat FROM assistant WHERE note_id=?", arrayOf(id)).use {
            if (it.moveToFirst()) JSONObject(it.getString(0)) else null
        }

    fun recevoirAnalyse(resultat: JSONObject): Boolean = synchronized(verrou) {
        val id = resultat.getString("id")
        val n = note(id) ?: return false
        if (!Assistant.correspond(n, resultat)) return false
        val date = resultat.getLong("updated")
        val avant = analyse(id)
        if (avant != null && avant.getLong("updated") >= date) return false
        db.replaceOrThrow("assistant", null, ContentValues().apply {
            put("note_id", id)
            put("updated", date)
            put("resultat", resultat.toString())
        })
        true
    }

    /** A new local revision number (strictly increasing on this device). */
    private fun prochaineRev(): Long {
        val r = (meta("rev")?.toLongOrNull() ?: 0L) + 1
        ecrireMeta("rev", r.toString())
        return r
    }

    // ---- notes

    private fun note(c: Cursor, o: Int = 0): Note {
        val sec = runCatching { JSONObject(c.getString(o + 9)) }.getOrNull()
        val del = c.getLong(o + 6)
        return Note(
            id = c.getString(o), title = c.getString(o + 1), body = c.getString(o + 2), folder = c.getString(o + 3),
            created = c.getLong(o + 4), modified = c.getLong(o + 5), deleted = del != 0L, purged = del == 2L,
            archive = c.getString(o + 10), pinned = c.getLong(o + 7) != 0L, source = c.getString(o + 8),
            secretsYes = sec?.optJSONArray("yes")?.let { a -> List(a.length()) { a.getString(it) } } ?: emptyList(),
            secretsNo = sec?.optJSONArray("no")?.let { a -> List(a.length()) { a.getString(it) } } ?: emptyList(),
        )
    }

    private fun notesOu(ou: String, args: Array<String> = emptyArray(), suite: String = ""): List<Note> =
        db.rawQuery("SELECT $COLS_NOTE FROM notes WHERE $ou $suite", args).use { c ->
            buildList { while (c.moveToNext()) add(note(c)) }
        }

    /** All live notes, most recently modified first. */
    fun notes(): List<Note> = notesOu("deleted=0", suite = "ORDER BY modified DESC")

    fun note(id: String): Note? = notesOu("id=?", arrayOf(id)).firstOrNull()

    /** Notes in the trash, most recently deleted first. */
    fun corbeille(): List<Note> = notesOu("deleted=1", suite = "ORDER BY modified DESC")

    /** Writes a note as is (timestamps untouched): imports and sync. */
    fun poserNote(n: Note) = synchronized(verrou) {
        db.beginTransaction()
        try {
            val rev = prochaineRev()
            val v = ContentValues().apply {
                put("id", n.id); put("title", n.title); put("body", n.body); put("folder", n.folder)
                put("created", n.created); put("modified", n.modified)
                put("deleted", if (n.purged) 2 else if (n.deleted) 1 else 0)
                put("pinned", if (n.pinned) 1 else 0); put("source", n.source)
                put("archive", n.archive)
                put("secrets", JSONObject().put("yes", JSONArray(n.secretsYes)).put("no", JSONArray(n.secretsNo)).toString())
                put("rev", rev)
            }
            db.insertWithOnConflict("notes", null, v, SQLiteDatabase.CONFLICT_REPLACE)
            if (n.deleted || analyse(n.id)?.let { !Assistant.correspond(n, it) } == true) {
                db.delete("assistant", "note_id=?", arrayOf(n.id))
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    /** Saves a local edit: bumps `modified`. Returns the saved note. */
    fun enregistrer(n: Note): Note {
        val m = n.actualiserArchive().copy(modified = maxOf(System.currentTimeMillis(), n.modified + 1))
        poserNote(m)
        return m
    }

    /** Applies a note from another device if it is newer (last write wins). */
    fun fusionnerNote(n: Note): Boolean = synchronized(verrou) {
        val local = note(n.id)
        if (local != null && !n.prioritaireSur(local)) return false
        poserNote(n)
        true
    }

    fun supprimer(id: String) {
        note(id)?.let { enregistrer(it.copy(deleted = true)) }
    }

    fun restaurer(id: String) {
        val n = note(id) ?: return
        if (n.purged) return
        enregistrer(n.copy(deleted = false))
        for (i in imagesDe(id, toutes = true)) {
            if (i.deleted) poserImage(i.copy(deleted = false, modified = maxOf(System.currentTimeMillis(), i.modified + 1)))
        }
    }

    /** Deletes for good: the text and pictures go, a tombstone stays for sync. */
    fun purger(id: String) {
        val n = note(id) ?: return
        enregistrer(n.copy(deleted = true, purged = true, title = "", body = "", secretsYes = emptyList(), secretsNo = emptyList()))
        db.delete("meta", "key IN (?,?)", arrayOf("taille:$id", "total_non:$id"))
        for (i in imagesDe(id, toutes = true)) {
            supprimerImage(i.id)
            cheminImage(i.id).delete()
            cheminOriginal(i.id).delete()
        }
    }

    fun viderCorbeille(): Int {
        val ids = corbeille().map { it.id }
        ids.forEach { purger(it) }
        return ids.size
    }

    /** Notes written here after revision [depuis] (sync), oldest first. */
    fun notesDepuisRev(depuis: Long, limite: Int): List<Pair<Long, Note>> =
        db.rawQuery("SELECT rev,$COLS_NOTE FROM notes WHERE rev>? ORDER BY rev LIMIT ?", arrayOf(depuis.toString(), limite.toString())).use { c ->
            buildList { while (c.moveToNext()) add(c.getLong(0) to note(c, 1)) }
        }

    fun imagesDepuisRev(depuis: Long, limite: Int): List<Pair<Long, ImageInfo>> =
        db.rawQuery("SELECT rev,$COLS_IMAGE FROM images WHERE rev>? ORDER BY rev LIMIT ?", arrayOf(depuis.toString(), limite.toString())).use { c ->
            buildList { while (c.moveToNext()) add(c.getLong(0) to image(c, 1)) }
        }

    // ---- images

    fun cheminImage(id: String) = File(dossier, "images/$id.png")
    /** The original, before any scribbles. */
    fun cheminOriginal(id: String) = File(dossier, "images/$id.orig.png")

    private fun image(c: Cursor, o: Int = 0): ImageInfo = ImageInfo(
        id = c.getString(o), noteId = c.getString(o + 1), created = c.getLong(o + 2), modified = c.getLong(o + 3),
        deleted = c.getLong(o + 4) != 0L,
        strokes = runCatching { Json.strokes(JSONArray(c.getString(o + 5))) }.getOrDefault(emptyList()),
        words = Json.mots(c.getString(o + 6)),
    )

    fun poserImage(i: ImageInfo) = synchronized(verrou) {
        db.beginTransaction()
        try {
            val rev = prochaineRev()
            val v = ContentValues().apply {
                put("id", i.id); put("note_id", i.noteId); put("created", i.created); put("modified", i.modified)
                put("deleted", if (i.deleted) 1 else 0); put("strokes", Json.strokes(i.strokes).toString())
                put("words", Json.mots(i.words)); put("rev", rev)
            }
            db.insertWithOnConflict("images", null, v, SQLiteDatabase.CONFLICT_REPLACE)
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun image(id: String): ImageInfo? =
        db.rawQuery("SELECT $COLS_IMAGE FROM images WHERE id=?", arrayOf(id)).use { if (it.moveToFirst()) image(it) else null }

    fun imagesDe(noteId: String, toutes: Boolean = false): List<ImageInfo> =
        db.rawQuery(
            "SELECT $COLS_IMAGE FROM images WHERE note_id=?" + (if (toutes) "" else " AND deleted=0") + " ORDER BY created",
            arrayOf(noteId),
        ).use { c -> buildList { while (c.moveToNext()) add(image(c)) } }

    /** All live pictures. */
    fun toutesImages(): List<ImageInfo> =
        db.rawQuery("SELECT $COLS_IMAGE FROM images WHERE deleted=0 ORDER BY created", null).use { c ->
            buildList { while (c.moveToNext()) add(image(c)) }
        }

    /** Stores a picture (any format Android reads, saved as PNG) for a note. */
    fun ajouterImage(noteId: String, octets: ByteArray): ImageInfo? {
        val brut = BitmapFactory.decodeByteArray(octets, 0, octets.size) ?: return null
        // Phone photos are large: at most 2048 px on the long side (sync sends the PNG).
        val cote = maxOf(brut.width, brut.height)
        val bmp = if (cote > 2048) {
            val k = 2048f / cote
            Bitmap.createScaledBitmap(brut, (brut.width * k).toInt().coerceAtLeast(1), (brut.height * k).toInt().coerceAtLeast(1), true)
        } else brut
        val id = UUID.randomUUID().toString()
        cheminOriginal(id).outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        cheminOriginal(id).copyTo(cheminImage(id), overwrite = true)
        val t = System.currentTimeMillis()
        val info = ImageInfo(id, noteId, t, t)
        poserImage(info)
        return info
    }

    fun supprimerImage(id: String) {
        image(id)?.let { poserImage(it.copy(deleted = true, modified = maxOf(System.currentTimeMillis(), it.modified + 1))) }
    }

    /** Applies a picture from another device (or an export) if newer. [png]: the original, or null. */
    fun appliquerImage(info: ImageInfo, png: ByteArray?): Boolean = synchronized(verrou) {
        val local = image(info.id)
        if (local != null && local.modified >= info.modified) return false
        if (png != null && png.isNotEmpty()) {
            cheminOriginal(info.id).writeBytes(png)
            rendre(info)
        }
        poserImage(info)
        true
    }

    /** Burns the scribbles into the picture (the desktop's scribble::render). */
    private fun rendre(info: ImageInfo) {
        if (info.strokes.isEmpty()) {
            cheminOriginal(info.id).copyTo(cheminImage(info.id), overwrite = true)
            return
        }
        val base = BitmapFactory.decodeFile(cheminOriginal(info.id).path) ?: return
        val bmp = base.copy(Bitmap.Config.ARGB_8888, true)
        val toile = Canvas(bmp)
        for (s in info.strokes) {
            val (x0, y0) = s.points.firstOrNull() ?: continue
            val chemin = Path().apply {
                moveTo(x0, y0)
                if (s.points.size == 1) lineTo(x0 + 0.01f, y0)
                for ((x, y) in s.points.drop(1)) lineTo(x, y)
            }
            val r = ((s.color shr 24) and 0xff).toInt()
            val g = ((s.color shr 16) and 0xff).toInt()
            val b = ((s.color shr 8) and 0xff).toInt()
            var a = (s.color and 0xff).toInt()
            if (s.highlighter) a = (a * 0.4f).toInt()
            toile.drawPath(chemin, Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                color = android.graphics.Color.argb(a, r, g, b)
                strokeWidth = s.width
                strokeCap = if (s.highlighter) Paint.Cap.SQUARE else Paint.Cap.ROUND
                strokeJoin = Paint.Join.ROUND
            })
        }
        cheminImage(info.id).outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    // ---- aggregates

    /** Every hashtag with how many notes use it, most used first. */
    fun compteHashtags(notes: List<Note>): List<Pair<String, Int>> {
        val m = HashMap<String, Int>()
        for (n in notes) for (t in Analyse.hashtags("${n.title}\n${n.body}")) m[t] = (m[t] ?: 0) + 1
        return m.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).map { it.key to it.value }
    }

    companion object {
        private const val COLS_NOTE = "id,title,body,folder,created,modified,deleted,pinned,source,secrets,archive"
        private const val COLS_IMAGE = "id,note_id,created,modified,deleted,strokes,words"

        /** The desktop's schema (store.rs), with the columns it added since. */
        private const val SCHEMA = """
CREATE TABLE IF NOT EXISTS notes(
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  folder TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL,
  modified INTEGER NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0,
  pinned INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL DEFAULT '',
  secrets TEXT NOT NULL DEFAULT '{}',
  rev INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS notes_modified ON notes(modified);
CREATE INDEX IF NOT EXISTS notes_source ON notes(source);
CREATE INDEX IF NOT EXISTS notes_rev ON notes(rev);
CREATE TABLE IF NOT EXISTS images(
  id TEXT PRIMARY KEY,
  note_id TEXT NOT NULL,
  created INTEGER NOT NULL,
  modified INTEGER NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0,
  strokes TEXT NOT NULL DEFAULT '[]',
  words TEXT NOT NULL DEFAULT '[]',
  rev INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS images_note ON images(note_id);
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL)
"""
    }
}
