import Foundation

/// Read-only suggestions from a paired computer. The phone never needs its API key.
struct Suggestion: Codable, Identifiable {
    let texte: String
    let genre: String
    let echeance: String

    var id: String { Secrets.empreinte(texte) }
    func cle(_ note: String) -> String { "ai_mark:\(note):\(id)" }

    static let rappel: Int64 = 3 * 60 * 60 * 1000

    static func visible(_ etat: String?, _ maintenant: Int64) -> Bool {
        if etat == "fait" { return false }
        guard let etat, etat.hasPrefix("plus_tard:"), let date = Int64(etat.dropFirst("plus_tard:".count)) else { return true }
        return maintenant >= date
    }
}

struct AnalyseAssistant: Codable {
    let id: String
    let fingerprint: String
    let updated: Int64
    let points: [Suggestion]

    static func empreinte(_ note: Note) -> String { Secrets.empreinte(note.title + "\n" + note.body) }

    func correspond(_ note: Note) -> Bool {
        !note.deleted && !note.purged && note.id == id && fingerprint == Self.empreinte(note)
    }

    func suggestions(_ note: Note) -> [Suggestion] {
        guard correspond(note) else { return [] }
        var vus = Set<String>()
        return points.compactMap { p in
            let texte = Secrets.masquer(p.texte.rogne, note.secretsYes)
            guard !texte.isEmpty, vus.insert(texte).inserted else { return nil }
            return Suggestion(texte: texte, genre: p.genre, echeance: p.echeance)
        }
    }
}

struct PageAssistant: Codable {
    let kind: String
    let device: String
    let since: Int64
    let cursor: Int64
    let items: [AnalyseAssistant]

    static func ouvrir(_ coffre: Coffre, _ blob: String, _ appareil: String, _ depuis: Int64) throws -> Self {
        let page = try JSONDecoder().decode(Self.self, from: coffre.ouvrir(blob))
        guard page.kind == "assistant", page.device == appareil, page.since == depuis,
              page.cursor >= depuis, page.items.allSatisfy({ $0.updated > depuis && $0.updated <= page.cursor })
        else { throw ErreurCalepin("Page de suggestions invalide") }
        return page
    }
}
