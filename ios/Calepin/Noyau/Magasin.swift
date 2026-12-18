import Foundation
import SQLite3
import UIKit

private let TRANSIENT = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

/// Local storage (port of Android's Magasin.kt, the desktop's src/store.rs):
/// one SQLite database with the same tables and columns, plus a folder of
/// pictures (`images/<id>.orig.png`, the original, and `images/<id>.png`,
/// with its scribbles burnt in). Every write takes a new local revision
/// (`rev`), which the server uses to pull what changed here.
/// Thread-safe: every access holds one lock (the UI and the sync thread share it).
final class Magasin: @unchecked Sendable {
    let dossier: URL
    private var db: OpaquePointer?
    private let verrou = NSRecursiveLock()

    /// Application Support/calepin (excluded from nothing: iOS backs it up with the phone).
    static var dossierParDefaut: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent("calepin", isDirectory: true)
    }

    init(dossier: URL = Magasin.dossierParDefaut) throws {
        self.dossier = dossier
        try FileManager.default.createDirectory(at: dossier.appendingPathComponent("images"), withIntermediateDirectories: true)
        let chemin = dossier.appendingPathComponent("calepin.db").path
        guard sqlite3_open_v2(chemin, &db, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX, nil) == SQLITE_OK else {
            throw ErreurCalepin("base illisible : \(chemin)")
        }
        sqlite3_busy_timeout(db, 5000)
        _ = try? executer("PRAGMA journal_mode=WAL")
        for s in Magasin.schema.split(separator: ";").map({ $0.trimmingCharacters(in: .whitespacesAndNewlines) }) where !s.isEmpty {
            try executer(s)
        }
        // Added after the desktop's first release: harmless once present.
        for s in [
            "ALTER TABLE images ADD COLUMN words TEXT NOT NULL DEFAULT '[]'",
            "ALTER TABLE notes ADD COLUMN archive TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE notes ADD COLUMN rev INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE images ADD COLUMN rev INTEGER NOT NULL DEFAULT 0",
        ] { _ = try? executer(s) }
    }

    deinit { sqlite3_close(db) }

    // MARK: SQL

    enum Valeur { case t(String), i(Int64) }

    private func executer(_ sql: String, _ args: [Valeur] = []) throws {
        try requete(sql, args) { _ in }
    }

    /// Runs `sql`, calling `ligne` for each result row.
    private func requete(_ sql: String, _ args: [Valeur] = [], _ ligne: (OpaquePointer) throws -> Void) throws {
        verrou.lock()
        defer { verrou.unlock() }
        var st: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK, let s = st else {
            throw ErreurCalepin("SQL : \(String(cString: sqlite3_errmsg(db)))")
        }
        defer { sqlite3_finalize(s) }
        for (k, a) in args.enumerated() {
            switch a {
            case .t(let v): sqlite3_bind_text(s, Int32(k + 1), v, -1, TRANSIENT)
            case .i(let v): sqlite3_bind_int64(s, Int32(k + 1), v)
            }
        }
        while true {
            let r = sqlite3_step(s)
            if r == SQLITE_ROW { try ligne(s); continue }
            if r == SQLITE_DONE { break }
            throw ErreurCalepin("SQL : \(String(cString: sqlite3_errmsg(db)))")
        }
    }

    private func texte(_ s: OpaquePointer, _ k: Int32) -> String {
        guard let c = sqlite3_column_text(s, k) else { return "" }
        return String(cString: c)
    }

    private func entier(_ s: OpaquePointer, _ k: Int32) -> Int64 { sqlite3_column_int64(s, k) }

    private func transaction<T>(_ f: () throws -> T) throws -> T {
        verrou.lock()
        defer { verrou.unlock() }
        try executer("BEGIN IMMEDIATE")
        do {
            let r = try f()
            try executer("COMMIT")
            return r
        } catch {
            _ = try? executer("ROLLBACK")
            throw error
        }
    }

    // MARK: meta

    func meta(_ cle: String) -> String? {
        var v: String?
        try? requete("SELECT value FROM meta WHERE key=?", [.t(cle)]) { v = texte($0, 0) }
        return v
    }

    func ecrireMeta(_ cle: String, _ valeur: String) {
        try? executer("INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)", [.t(cle), .t(valeur)])
    }

    func analyse(_ id: String) -> AnalyseAssistant? {
        var resultat: AnalyseAssistant?
        try? requete("SELECT resultat FROM assistant WHERE note_id=?", [.t(id)]) {
            resultat = try? JSONDecoder().decode(AnalyseAssistant.self, from: Data(texte($0, 0).utf8))
        }
        return resultat
    }

    /// Commit cache and cursor together. This never changes the note revision.
    func recevoirAnalyses(_ page: PageAssistant, _ cle: String) throws -> Int {
        try transaction {
            var changements = 0
            for a in page.items {
                guard let n = note(a.id), a.correspond(n), (analyse(a.id)?.updated ?? 0) < a.updated else { continue }
                let json = String(decoding: try JSONEncoder().encode(a), as: UTF8.self)
                try executer("INSERT OR REPLACE INTO assistant(note_id,updated,resultat) VALUES(?,?,?)",
                             [.t(a.id), .i(a.updated), .t(json)])
                changements += 1
            }
            try executer("INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)", [.t(cle), .t(String(page.cursor))])
            return changements
        }
    }

    /// A new local revision number (strictly increasing on this device).
    private func prochaineRev() -> Int64 {
        let r = (Int64(meta("rev") ?? "") ?? 0) + 1
        ecrireMeta("rev", String(r))
        return r
    }

    // MARK: notes

    private static let colsNote = "id,title,body,folder,created,modified,deleted,pinned,source,secrets,archive"
    private static let colsImage = "id,note_id,created,modified,deleted,strokes,words"

    private func note(_ s: OpaquePointer, _ o: Int32 = 0) -> Note {
        let sec = (try? JSONSerialization.jsonObject(with: Data(texte(s, o + 9).utf8))) as? [String: Any]
        let del = entier(s, o + 6)
        return Note(
            id: texte(s, o), title: texte(s, o + 1), body: texte(s, o + 2), folder: texte(s, o + 3),
            created: entier(s, o + 4), modified: entier(s, o + 5), deleted: del != 0, purged: del == 2,
            pinned: entier(s, o + 7) != 0, source: texte(s, o + 8),
            secretsYes: Json.liste(sec?["yes"]), secretsNo: Json.liste(sec?["no"]), archive: texte(s, o + 10)
        )
    }

    private func notesOu(_ ou: String, _ args: [Valeur] = [], _ suite: String = "") -> [Note] {
        var l: [Note] = []
        try? requete("SELECT \(Magasin.colsNote) FROM notes WHERE \(ou) \(suite)", args) { l.append(note($0)) }
        return l
    }

    /// All live notes, most recently modified first.
    func notes() -> [Note] { notesOu("deleted=0", [], "ORDER BY modified DESC") }

    func note(_ id: String) -> Note? { notesOu("id=?", [.t(id)]).first }

    /// Notes in the trash, most recently deleted first.
    func corbeille() -> [Note] { notesOu("deleted=1", [], "ORDER BY modified DESC") }

    /// Writes a note as is (timestamps untouched): imports and sync.
    func poserNote(_ n: Note) {
        _ = try? transaction {
            let rev = prochaineRev()
            if n.deleted || analyse(n.id)?.correspond(n) == false {
                try executer("DELETE FROM assistant WHERE note_id=?", [.t(n.id)])
            }
            let sec = Json.texte(["yes": n.secretsYes, "no": n.secretsNo])
            try executer(
                "INSERT OR REPLACE INTO notes(id,title,body,folder,created,modified,deleted,pinned,source,secrets,archive,rev) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
                [.t(n.id), .t(n.title), .t(n.body), .t(n.folder), .i(n.created), .i(n.modified),
                 .i(n.purged ? 2 : n.deleted ? 1 : 0), .i(n.pinned ? 1 : 0), .t(n.source), .t(sec), .t(n.archive), .i(rev)]
            )
        }
    }

    /// Saves a local edit: bumps `modified`. Returns the saved note.
    @discardableResult
    func enregistrer(_ n: Note) -> Note {
        var m = n
        m.actualiserArchive()
        m.modified = max(maintenantMs(), n.modified + 1)
        poserNote(m)
        return m
    }

    /// Applies a note from another device if it is newer (last write wins).
    func fusionnerNote(_ n: Note) -> Bool {
        verrou.lock()
        defer { verrou.unlock() }
        if let local = note(n.id), !n.prioritaireSur(local) { return false }
        poserNote(n)
        return true
    }

    func supprimer(_ id: String) {
        guard var n = note(id) else { return }
        n.deleted = true
        enregistrer(n)
    }

    func restaurer(_ id: String) {
        guard var n = note(id), !n.purged else { return }
        n.deleted = false
        enregistrer(n)
        for var i in imagesDe(id, toutes: true) where i.deleted {
            i.deleted = false
            i.modified = max(maintenantMs(), i.modified + 1)
            poserImage(i)
        }
    }

    /// Deletes for good: the text and pictures go, a tombstone stays for sync.
    func purger(_ id: String) {
        guard var n = note(id) else { return }
        n.deleted = true; n.purged = true; n.title = ""; n.body = ""; n.secretsYes = []; n.secretsNo = []
        enregistrer(n)
        try? executer("DELETE FROM meta WHERE key IN (?,?)", [.t("taille:\(id)"), .t("total_non:\(id)")])
        for i in imagesDe(id, toutes: true) {
            supprimerImage(i.id)
            try? FileManager.default.removeItem(at: cheminImage(i.id))
            try? FileManager.default.removeItem(at: cheminOriginal(i.id))
        }
    }

    @discardableResult
    func viderCorbeille() -> Int {
        let ids = corbeille().map(\.id)
        ids.forEach(purger)
        return ids.count
    }

    /// Notes written here after revision `depuis` (sync), oldest first.
    func notesDepuisRev(_ depuis: Int64, _ limite: Int) -> [(Int64, Note)] {
        var l: [(Int64, Note)] = []
        try? requete("SELECT rev,\(Magasin.colsNote) FROM notes WHERE rev>? ORDER BY rev LIMIT ?", [.i(depuis), .i(Int64(limite))]) {
            l.append((entier($0, 0), note($0, 1)))
        }
        return l
    }

    func imagesDepuisRev(_ depuis: Int64, _ limite: Int) -> [(Int64, ImageInfo)] {
        var l: [(Int64, ImageInfo)] = []
        try? requete("SELECT rev,\(Magasin.colsImage) FROM images WHERE rev>? ORDER BY rev LIMIT ?", [.i(depuis), .i(Int64(limite))]) {
            l.append((entier($0, 0), image($0, 1)))
        }
        return l
    }

    // MARK: images

    func cheminImage(_ id: String) -> URL { dossier.appendingPathComponent("images/\(id).png") }
    /// The original, before any scribbles.
    func cheminOriginal(_ id: String) -> URL { dossier.appendingPathComponent("images/\(id).orig.png") }

    private func image(_ s: OpaquePointer, _ o: Int32 = 0) -> ImageInfo {
        ImageInfo(
            id: texte(s, o), noteId: texte(s, o + 1), created: entier(s, o + 2), modified: entier(s, o + 3),
            deleted: entier(s, o + 4) != 0,
            strokes: Json.strokes(try? JSONSerialization.jsonObject(with: Data(texte(s, o + 5).utf8))),
            words: Json.mots(texte(s, o + 6))
        )
    }

    func poserImage(_ i: ImageInfo) {
        _ = try? transaction {
            let rev = prochaineRev()
            try executer(
                "INSERT OR REPLACE INTO images(id,note_id,created,modified,deleted,strokes,words,rev) VALUES(?,?,?,?,?,?,?,?)",
                [.t(i.id), .t(i.noteId), .i(i.created), .i(i.modified), .i(i.deleted ? 1 : 0),
                 .t(Json.texte(Json.strokes(i.strokes))), .t(Json.mots(i.words)), .i(rev)]
            )
        }
    }

    func image(_ id: String) -> ImageInfo? {
        var r: ImageInfo?
        try? requete("SELECT \(Magasin.colsImage) FROM images WHERE id=?", [.t(id)]) { r = image($0) }
        return r
    }

    func imagesDe(_ noteId: String, toutes: Bool = false) -> [ImageInfo] {
        var l: [ImageInfo] = []
        try? requete("SELECT \(Magasin.colsImage) FROM images WHERE note_id=?" + (toutes ? "" : " AND deleted=0") + " ORDER BY created", [.t(noteId)]) {
            l.append(image($0))
        }
        return l
    }

    /// All live pictures.
    func toutesImages() -> [ImageInfo] {
        var l: [ImageInfo] = []
        try? requete("SELECT \(Magasin.colsImage) FROM images WHERE deleted=0 ORDER BY created") { l.append(image($0)) }
        return l
    }

    /// Stores a picture (any format iOS reads, saved as PNG) for a note.
    func ajouterImage(_ noteId: String, _ octets: Data) -> ImageInfo? {
        guard let brut = UIImage(data: octets) else { return nil }
        // Phone photos are large: at most 2048 px on the long side (sync sends the PNG).
        let px = CGSize(width: brut.size.width * brut.scale, height: brut.size.height * brut.scale)
        let cote = max(px.width, px.height)
        let k = cote > 2048 ? 2048 / cote : 1
        let taille = CGSize(width: max(1, (px.width * k).rounded(.down)), height: max(1, (px.height * k).rounded(.down)))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        // Drawn once: the photo's orientation is applied, as Android's decoder does.
        let png = UIGraphicsImageRenderer(size: taille, format: format).pngData { _ in brut.draw(in: CGRect(origin: .zero, size: taille)) }
        let id = UUID().uuidString.lowercased()
        do {
            try png.write(to: cheminOriginal(id))
            try png.write(to: cheminImage(id))
        } catch { return nil }
        let t = maintenantMs()
        let info = ImageInfo(id: id, noteId: noteId, created: t, modified: t)
        poserImage(info)
        return info
    }

    func supprimerImage(_ id: String) {
        guard var i = image(id) else { return }
        i.deleted = true
        i.modified = max(maintenantMs(), i.modified + 1)
        poserImage(i)
    }

    /// Applies a picture from another device (or an export) if newer. `png`: the original, or nil.
    @discardableResult
    func appliquerImage(_ info: ImageInfo, _ png: Data?) -> Bool {
        verrou.lock()
        defer { verrou.unlock() }
        if let local = image(info.id), local.modified >= info.modified { return false }
        if let p = png, !p.isEmpty {
            try? p.write(to: cheminOriginal(info.id))
            rendre(info)
        }
        poserImage(info)
        return true
    }

    /// Burns the scribbles into the picture (the desktop's scribble::render).
    private func rendre(_ info: ImageInfo) {
        let fm = FileManager.default
        if info.strokes.isEmpty {
            try? fm.removeItem(at: cheminImage(info.id))
            try? fm.copyItem(at: cheminOriginal(info.id), to: cheminImage(info.id))
            return
        }
        guard let base = UIImage(contentsOfFile: cheminOriginal(info.id).path)?.cgImage else { return }
        let taille = CGSize(width: base.width, height: base.height)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let png = UIGraphicsImageRenderer(size: taille, format: format).pngData { ctx in
            UIImage(cgImage: base).draw(in: CGRect(origin: .zero, size: taille))
            let g = ctx.cgContext
            for s in info.strokes {
                guard let p0 = s.points.first, p0.count >= 2 else { continue }
                let r = CGFloat((s.color >> 24) & 0xff) / 255, gr = CGFloat((s.color >> 16) & 0xff) / 255
                let b = CGFloat((s.color >> 8) & 0xff) / 255
                var a = CGFloat(s.color & 0xff) / 255
                if s.highlighter { a *= 0.4 }
                g.setStrokeColor(UIColor(red: r, green: gr, blue: b, alpha: a).cgColor)
                g.setLineWidth(CGFloat(s.width))
                g.setLineCap(s.highlighter ? .square : .round)
                g.setLineJoin(.round)
                g.beginPath()
                g.move(to: CGPoint(x: p0[0], y: p0[1]))
                if s.points.count == 1 { g.addLine(to: CGPoint(x: p0[0] + 0.01, y: p0[1])) }
                for p in s.points.dropFirst() where p.count >= 2 { g.addLine(to: CGPoint(x: p[0], y: p[1])) }
                g.strokePath()
            }
        }
        try? png.write(to: cheminImage(info.id))
    }

    // MARK: aggregates

    /// Every hashtag with how many notes use it, most used first.
    func compteHashtags(_ notes: [Note]) -> [(String, Int)] {
        var m: [String: Int] = [:]
        for n in notes { for t in Analyse.hashtags("\(n.title)\n\(n.body)") { m[t, default: 0] += 1 } }
        return m.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key.utf16.lexicographicallyPrecedes($1.key.utf16) }.map { ($0.key, $0.value) }
    }

    /// The desktop's schema (store.rs), with the columns it added since.
    private static let schema = """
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
    CREATE TABLE IF NOT EXISTS assistant(note_id TEXT PRIMARY KEY, updated INTEGER NOT NULL, resultat TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL)
    """
}
