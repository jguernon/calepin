import Foundation

/// What the app and its widgets share, in their App Group: the app writes what
/// the widgets show (never the notes themselves: only the open tasks and loops,
/// confirmed passwords hidden), and the widgets write what was settled there,
/// which the app applies when it comes back.
enum Partage {
    static let groupe = "group.ca.calepin"

    struct Tache: Codable, Equatable {
        let note: String
        let titre: String
        let ligne: Int
        let texte: String
    }

    struct Boucle: Codable, Equatable {
        let note: String
        let ligne: Int
        let texte: String
        let meta: String
    }

    struct Etat: Codable, Equatable {
        var anglais: Bool
        var theme: String
        var iconeBlanche: Bool
        var taches: [Tache]
        var boucles: [Boucle]
    }

    /// Settled from a widget: a task done, or a loop closed.
    struct Geste: Codable, Equatable {
        let note: String
        let ligne: Int
        let texte: String
        let boucle: Bool
    }

    /// Nil when the app isn't signed with the App Group (the unsigned .ipa): the widgets stay empty.
    private static let dossier = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: groupe)

    private static func lire<T: Decodable>(_ nom: String, _ dans: URL?) -> T? {
        guard let f = dans?.appendingPathComponent(nom), let d = try? Data(contentsOf: f) else { return nil }
        return try? JSONDecoder().decode(T.self, from: d)
    }

    private static func ecrire(_ v: some Encodable, _ nom: String, _ dans: URL?) {
        guard let f = dans?.appendingPathComponent(nom), let d = try? JSONEncoder().encode(v) else { return }
        try? d.write(to: f, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }

    static func etat() -> Etat? { lire("widgets.json", dossier) }
    static func ecrireEtat(_ e: Etat) { ecrire(e, "widgets.json", dossier) }

    /// One file per gesture: the app and the widgets never write the same one.
    static func ajouterGeste(_ g: Geste) {
        guard let d = dossier?.appendingPathComponent("gestes") else { return }
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        ecrire(g, String(format: "%.6f-%@.json", Date().timeIntervalSince1970, UUID().uuidString), d)
    }

    private static func fichiersGestes() -> [URL] {
        guard let d = dossier?.appendingPathComponent("gestes") else { return [] }
        return ((try? FileManager.default.contentsOfDirectory(at: d, includingPropertiesForKeys: nil)) ?? [])
            .filter { $0.pathExtension == "json" }.sorted { $0.lastPathComponent < $1.lastPathComponent }
    }

    static func gestes() -> [Geste] {
        fichiersGestes().compactMap { (try? Data(contentsOf: $0)).flatMap { try? JSONDecoder().decode(Geste.self, from: $0) } }
    }

    /// The gestures made since last time, oldest first; they are then forgotten.
    static func prendreGestes() -> [Geste] {
        let f = fichiersGestes(), g = gestes()
        f.forEach { try? FileManager.default.removeItem(at: $0) }
        return g
    }
}
