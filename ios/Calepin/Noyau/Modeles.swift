import Foundation

/// The desktop's `Note`, `ImageInfo` and `Stroke` (src/store.rs, Android's
/// Modeles.kt), and their JSON exactly as serde writes them: the sync
/// payloads and the export file are read and written by every app.
struct Note: Equatable, Identifiable, Hashable {
    var id: String
    var title: String = ""
    var body: String = ""
    /// Folder path, "/"-separated ("" = no folder).
    var folder: String = ""
    var created: Int64
    var modified: Int64
    var deleted: Bool = false
    /// Emptied from the trash: a tombstone (no text) so other devices drop it too.
    var purged: Bool = false
    var pinned: Bool = false
    /// Where an imported note came from, so a second import updates instead of duplicating.
    var source: String = ""
    /// Confirmed passwords (fingerprints): hidden until touched.
    var secretsYes: [String] = []
    /// "Not a password": never asked again.
    var secretsNo: [String] = []
    var archive = ""

    // Same order as Note::wins_over in Rust, including non-normalized UTF-8.
    func prioritaireSur(_ other: Note) -> Bool {
        if modified != other.modified { return modified > other.modified }
        if purged != other.purged { return purged }
        if deleted != other.deleted { return deleted }
        if created != other.created { return created > other.created }
        for (a, b) in [(title, other.title), (body, other.body), (folder, other.folder)] {
            if !a.utf8.elementsEqual(b.utf8) { return b.utf8.lexicographicallyPrecedes(a.utf8) }
        }
        if pinned != other.pinned { return pinned }
        if !source.utf8.elementsEqual(other.source.utf8) { return other.source.utf8.lexicographicallyPrecedes(source.utf8) }
        if archive != other.archive { return other.archive.utf8.lexicographicallyPrecedes(archive.utf8) }
        for (a, b) in [(secretsYes, other.secretsYes), (secretsNo, other.secretsNo)] {
            for (x, y) in zip(a, b) {
                if !x.utf8.elementsEqual(y.utf8) { return y.utf8.lexicographicallyPrecedes(x.utf8) }
            }
            if a.count != b.count { return a.count > b.count }
        }
        return false
    }

    var titreAffiche: String { Analyse.titreAffiche(title, body) }

    static func nouvelle(_ titre: String = "", _ corps: String = "", _ dossier: String = "") -> Note {
        let t = maintenantMs()
        return Note(id: UUID().uuidString.lowercased(), title: titre, body: corps, folder: dossier, created: t, modified: t)
    }
}

func maintenantMs() -> Int64 { Int64((Date().timeIntervalSince1970 * 1000).rounded(.down)) }

/// A pen stroke drawn over a picture, in image pixels. `color` is RGBA.
struct Stroke: Equatable, Hashable {
    var color: Int64
    var width: Double
    var highlighter: Bool
    var points: [[Double]]
}

struct ImageInfo: Equatable, Identifiable, Hashable {
    var id: String
    var noteId: String
    var created: Int64
    var modified: Int64
    var deleted: Bool = false
    var strokes: [Stroke] = []
    /// Words attached to the photo, to find it again.
    var words: [String] = []
}

/// serde JSON (same field names and defaults as the desktop).
enum Json {
    typealias Objet = [String: Any]

    static func i64(_ v: Any?) -> Int64? {
        if let n = v as? NSNumber { return n.int64Value }
        return nil
    }

    static func liste(_ v: Any?) -> [String] { (v as? [Any])?.compactMap { $0 as? String } ?? [] }

    static func note(_ n: Note) -> Objet {
        [
            "id": n.id, "title": n.title, "body": n.body, "folder": n.folder,
            "created": NSNumber(value: n.created), "modified": NSNumber(value: n.modified),
            "deleted": n.deleted, "purged": n.purged, "pinned": n.pinned, "source": n.source, "archive": n.archive,
            "secrets": ["yes": n.secretsYes, "no": n.secretsNo],
        ]
    }

    static func note(_ o: Objet) throws -> Note {
        guard let id = o["id"] as? String, let c = i64(o["created"]), let m = i64(o["modified"]) else { throw ErreurCalepin("note illisible") }
        let s = o["secrets"] as? Objet
        return Note(
            id: id, title: o["title"] as? String ?? "", body: o["body"] as? String ?? "", folder: o["folder"] as? String ?? "",
            created: c, modified: m, deleted: o["deleted"] as? Bool ?? false, purged: o["purged"] as? Bool ?? false,
            pinned: o["pinned"] as? Bool ?? false, source: o["source"] as? String ?? "",
            secretsYes: liste(s?["yes"]), secretsNo: liste(s?["no"]), archive: o["archive"] as? String ?? ""
        )
    }

    static func stroke(_ s: Stroke) -> Objet {
        ["color": NSNumber(value: s.color), "width": s.width, "highlighter": s.highlighter, "points": s.points]
    }

    static func stroke(_ o: Objet) throws -> Stroke {
        guard let c = i64(o["color"]), let w = (o["width"] as? NSNumber)?.doubleValue else { throw ErreurCalepin("trait illisible") }
        let pts = (o["points"] as? [Any] ?? []).compactMap { p -> [Double]? in
            guard let a = p as? [Any], a.count >= 2, let x = (a[0] as? NSNumber)?.doubleValue, let y = (a[1] as? NSNumber)?.doubleValue else { return nil }
            return [x, y]
        }
        return Stroke(color: c, width: w, highlighter: o["highlighter"] as? Bool ?? false, points: pts)
    }

    static func strokes(_ l: [Stroke]) -> [Objet] { l.map(stroke) }
    static func strokes(_ a: Any?) -> [Stroke] { (a as? [Any] ?? []).compactMap { ($0 as? Objet).flatMap { try? stroke($0) } } }

    static func image(_ i: ImageInfo) -> Objet {
        [
            "id": i.id, "note_id": i.noteId, "created": NSNumber(value: i.created), "modified": NSNumber(value: i.modified),
            "deleted": i.deleted, "strokes": strokes(i.strokes), "words": i.words,
        ]
    }

    static func image(_ o: Objet) throws -> ImageInfo {
        guard let id = o["id"] as? String, let n = o["note_id"] as? String, let c = i64(o["created"]), let m = i64(o["modified"]) else {
            throw ErreurCalepin("image illisible")
        }
        return ImageInfo(id: id, noteId: n, created: c, modified: m, deleted: o["deleted"] as? Bool ?? false,
                         strokes: strokes(o["strokes"]), words: liste(o["words"]))
    }

    static func texte(_ o: Any) -> String {
        let d = (try? JSONSerialization.data(withJSONObject: o, options: [.withoutEscapingSlashes])) ?? Data("{}".utf8)
        return String(decoding: d, as: UTF8.self)
    }

    static func donnees(_ o: Any) -> Data {
        (try? JSONSerialization.data(withJSONObject: o, options: [.withoutEscapingSlashes])) ?? Data("{}".utf8)
    }

    static func objet(_ d: Data) throws -> Objet {
        guard let o = try JSONSerialization.jsonObject(with: d) as? Objet else { throw ErreurCalepin("JSON illisible") }
        return o
    }

    static func mots(_ a: [String]) -> String { texte(a) }
    static func mots(_ s: String) -> [String] { liste(try? JSONSerialization.jsonObject(with: Data(s.utf8))) }
}

struct ErreurCalepin: LocalizedError {
    let message: String
    init(_ m: String) { message = m }
    var errorDescription: String? { message }
}

// Same wire format as src/archive.rs. Only local saves may start the timer.
extension Note {
    var echeanceArchive: Int64? {
        guard archive.hasPrefix("at:") || archive.hasPrefix("done:"),
              let ms = Int64(archive.drop(while: { $0 != ":" }).dropFirst()), ms > 0 else { return nil }
        return ms
    }

    func archivee(_ now: Int64 = maintenantMs()) -> Bool { echeanceArchive.map { $0 <= now } ?? false }

    mutating func actualiserArchive(_ now: Int64 = maintenantMs()) {
        if deleted { archive = "off"; return }
        guard !archivee(now), archive == "done" || archive.hasPrefix("done:") else { return }
        let liste = Analyse.taches(body)
        if liste.isEmpty || liste.contains(where: { !$0.faite }) { archive = "done" }
        else if echeanceArchive == nil { archive = "done:\(now + 86_400_000)" }
    }
}

func suggererArchive(_ titre: String, _ corps: String) -> Bool {
    let debut = titre + " " + corps.prefix { !$0.isNewline }
    let mots = Set(debut.lowercased().components(separatedBy: CharacterSet.alphanumerics.inverted))
    if !mots.isDisjoint(with: ["weekly", "daily", "recurring", "hebdo", "hebdomadaire", "routine", "quotidien"]) { return false }
    let nb = Analyse.taches(corps).count
    return nb > 0 && (!mots.isDisjoint(with: ["épicerie", "epicerie", "courses", "achats", "groceries", "grocery", "shopping"])
        || (nb >= 2 && corps.components(separatedBy: .newlines).filter { !$0.estBlanc }.count == nb))
}
