import Foundation

/// Sync with the user's Calepin server (port of Android's Synchro.kt and the
/// desktop's src/sync.rs, same wire format). The iPhone is a client only: it
/// neither serves nor sends LAN beacons (iOS suspends apps in the background
/// and a phone sits behind NATs). For each address typed (the server's
/// Tailscale name), a round:
/// - `GET /v1/<vault>/hello` → the server's device id;
/// - `GET /v1/<vault>/changes?since=<rev>` until `more` is false, every record
///   opened with the vault key and merged (last write wins on `modified`);
/// - `POST /v1/<vault>/push` with what changed here since the last push.
/// Per peer the cursors are `sync_cursor:<device>` and `sync_pushed:<device>`.
enum Synchro {
    static let portService = 47910
    private static let page = 200
    private static let pageOctets = 8 << 20
    private static let metaCode = "sync_code"
    private static let metaPairs = "sync_peers"

    // MARK: settings

    static func coffre(_ m: Magasin) -> Coffre? {
        guard let c = m.meta(metaCode), !c.isEmpty else { return nil }
        return try? Coffre.lire(c)
    }

    static func rejoindre(_ m: Magasin, _ c: Coffre) { m.ecrireMeta(metaCode, c.code()) }
    static func quitter(_ m: Magasin) { m.ecrireMeta(metaCode, "") }

    /// This device's id (random, made once): 12 hex chars as the desktop's.
    static func idAppareil(_ m: Magasin) -> String {
        if let d = m.meta("device_id"), !d.isEmpty { return d }
        let d = String(UUID().uuidString.lowercased().replacingOccurrences(of: "-", with: "").prefix(12))
        m.ecrireMeta("device_id", d)
        return d
    }

    /// Addresses typed by hand (`host` or `host:port`).
    static func pairsManuels(_ m: Magasin) -> [String] {
        (m.meta(metaPairs) ?? "").split(whereSeparator: { $0 == "," || $0 == " " || $0 == "\n" })
            .map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    static func ecrirePairs(_ m: Magasin, _ pairs: [String]) { m.ecrireMeta(metaPairs, pairs.joined(separator: ",")) }

    // MARK: records

    /// The records written here after `depuis`, sealed, one page; and whether more remain.
    static func changements(_ m: Magasin, _ c: Coffre, _ depuis: Int64) throws -> ([[String: Any]], Bool) {
        var tous: [(Int64, [String: Any])] = []
        for (r, n) in m.notesDepuisRev(depuis, page) { tous.append((r, ["kind": "note", "note": Json.note(n)])) }
        for (r, i) in m.imagesDepuisRev(depuis, page) {
            let png = i.deleted ? "" : ((try? Data(contentsOf: m.cheminOriginal(i.id)))?.base64EncodedString() ?? "")
            tous.append((r, ["kind": "image", "info": Json.image(i), "png": png]))
        }
        tous.sort { $0.0 < $1.0 }
        let plein = tous.count >= page
        var out: [[String: Any]] = []
        var octets = 0
        for (rev, p) in tous.prefix(page) {
            let blob = try c.sceller(Json.donnees(p))
            octets += blob.utf8.count
            out.append(["rev": NSNumber(value: rev), "blob": blob])
            if octets > pageOctets { return (out, true) }
        }
        return (out, plein)
    }

    /// Opens and merges one record's blob; true when it changed something here.
    static func appliquer(_ m: Magasin, _ c: Coffre, _ blob: String) -> Bool {
        guard let clair = try? c.ouvrir(blob), let p = try? Json.objet(clair) else { return false }
        switch p["kind"] as? String {
        case "note":
            guard let o = p["note"] as? [String: Any], let n = try? Json.note(o) else { return false }
            return m.fusionnerNote(n)
        case "image":
            guard let o = p["info"] as? [String: Any], let i = try? Json.image(o) else { return false }
            let png = p["png"] as? String ?? ""
            return m.appliquerImage(i, png.isEmpty ? nil : Data(base64Encoded: png))
        default:
            return false
        }
    }

    // MARK: HTTP

    private static let session: URLSession = {
        let c = URLSessionConfiguration.ephemeral
        c.timeoutIntervalForRequest = 20
        c.timeoutIntervalForResource = 120
        c.waitsForConnectivity = false
        c.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: c)
    }()

    private static func obtenir(_ url: String) async throws -> [String: Any] {
        guard let u = URL(string: url) else { throw ErreurCalepin("adresse invalide") }
        var r = URLRequest(url: u)
        r.timeoutInterval = 20
        let (d, rep) = try await session.data(for: r)
        let code = (rep as? HTTPURLResponse)?.statusCode ?? 0
        guard code == 200 else { throw ErreurCalepin("HTTP \(code)") }
        return try Json.objet(d)
    }

    private static func envoyer(_ url: String, _ corps: [String: Any], delai: TimeInterval = 60) async throws -> (Int, Data) {
        guard let u = URL(string: url) else { throw ErreurCalepin("adresse invalide") }
        var r = URLRequest(url: u)
        r.httpMethod = "POST"
        r.timeoutInterval = delai
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        r.httpBody = Json.donnees(corps)
        let (d, rep) = try await session.data(for: r)
        return ((rep as? HTTPURLResponse)?.statusCode ?? 0, d)
    }

    /// Leaves the server what changed here since the last push (it can't come and pull from a phone).
    private static func pousserVers(_ m: Magasin, _ c: Coffre, _ base: String, _ appareil: String) async throws {
        let cle = "sync_pushed:\(appareil)"
        var depuis = Int64(m.meta(cle) ?? "") ?? 0
        while true {
            let (recs, plus) = try changements(m, c, depuis)
            guard let dernier = recs.last.flatMap({ Json.i64($0["rev"]) }) else { break }
            let (code, _) = try await envoyer("\(base)/push", ["device": idAppareil(m), "records": recs])
            guard code == 200 else { throw ErreurCalepin("HTTP \(code)") }
            depuis = dernier
            m.ecrireMeta(cle, String(depuis))
            if !plus { break }
        }
    }

    /// Pulls everything new from one peer, then pushes ours; returns the number of changes applied.
    static func tirerDe(_ m: Magasin, _ c: Coffre, _ adresse: String, _ moi: String) async throws -> Int {
        let base = "\(Coffre.url(adresse))/v1/\(c.idCoffre())"
        let bonjour = try await obtenir("\(base)/hello")
        let appareil = bonjour["device"] as? String ?? ""
        if appareil.isEmpty || appareil == moi { return 0 }
        let cleCurseur = "sync_cursor:\(appareil)"
        var depuis = Int64(m.meta(cleCurseur) ?? "") ?? 0
        var appliques = 0
        while true {
            let rep = try await obtenir("\(base)/changes?since=\(depuis)")
            let recs = rep["records"] as? [[String: Any]] ?? []
            for r in recs {
                if let rev = Json.i64(r["rev"]) { depuis = max(depuis, rev) }
                if let blob = r["blob"] as? String, appliquer(m, c, blob) { appliques += 1 }
            }
            m.ecrireMeta(cleCurseur, String(depuis))
            if recs.isEmpty || (rep["more"] as? Bool) != true { break }
        }
        if (bonjour["push"] as? Bool) == true { try await pousserVers(m, c, base, appareil) }
        if let blob = bonjour["shares"] as? String,
           let retour = try? await Partages.shared.recevoir(c, blob),
           bonjour["push"] as? Bool == true {
            _ = try? await envoyer("\(base)/shares", ["blob": retour])
        }
        // Older servers have no assistant endpoint. An unavailable cache
        // must never interrupt the normal exchange of notes and pictures.
        if bonjour["assistant"] as? Bool == true {
            let cle = "ai_cursor:\(c.idCoffre()):\(appareil)"
            var curseur = Int64(m.meta(cle) ?? "") ?? 0
            for _ in 0..<8 {
                guard let rep = try? await obtenir("\(base)/assistant?since=\(curseur)"),
                      let blob = rep["blob"] as? String,
                      let page = try? PageAssistant.ouvrir(c, blob, appareil, curseur),
                      page.cursor > curseur, let n = try? m.recevoirAnalyses(page, cle) else { break }
                appliques += n
                curseur = page.cursor
            }
        }
        return appliques
    }

    /// Pairs with the server at `adresse` using its 6-digit code: gets the vault, keeps the address.
    static func jumeler(_ m: Magasin, _ adresse: String, _ code: String) async throws {
        let chiffres = String(code.filter { $0.isASCII && $0.isNumber })
        let (statut, d): (Int, Data)
        do {
            (statut, d) = try await envoyer("\(Coffre.url(adresse))/v1/jumeler", ["code": chiffres], delai: 15)
        } catch {
            throw ErreurCalepin("serveur injoignable : \(error.localizedDescription)")
        }
        let j = (try? Json.objet(d)) ?? [:]
        guard statut == 200 else { throw ErreurCalepin(j["texte"] as? String ?? "refusé (HTTP \(statut))") }
        rejoindre(m, try Coffre.lire(j["coffre"] as? String ?? ""))
        ecrirePairs(m, [adresse])
    }

    struct Rapport { let pairs: Int; let joints: Int; let appliques: Int; let erreur: String? }

    /// One round over the hand-typed peers (the server).
    static func tour(_ m: Magasin) async throws -> Rapport {
        guard let c = coffre(m) else { throw ErreurCalepin("pas de synchro configurée") }
        let moi = idAppareil(m)
        var vus = Set<String>()
        let adresses = pairsManuels(m).filter { vus.insert($0).inserted }
        var joints = 0, appliques = 0
        var erreur: String?
        for a in adresses {
            do {
                appliques += try await tirerDe(m, c, a, moi)
                joints += 1
            } catch {
                erreur = error.localizedDescription
            }
        }
        return Rapport(pairs: adresses.count, joints: joints, appliques: appliques, erreur: erreur)
    }
}

/// The sync loop while the app is in front: a round every 20 s, or right away
/// when asked (a local change, back in front). « etat » is the desktop's
/// status string: "", "searching", "ok <reached> <peers> <HH:MM>" or "err <message>".
@MainActor
final class Synchroniseur {
    static let shared = Synchroniseur()
    private(set) var etat = ""
    private var relance = true
    private var tache: Task<Void, Never>?
    private var dernierTour = Date.distantPast
    private var enCours = false

    func demarrer(_ m: Magasin, applique: @escaping @MainActor () -> Void) {
        guard tache == nil else { return }
        tache = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 500_000_000)
                guard let self else { return }
                await self.peutEtreUnTour(m, applique)
            }
        }
    }

    private func peutEtreUnTour(_ m: Magasin, _ applique: @MainActor () -> Void) async {
        if Synchro.coffre(m) == nil { etat = ""; return }
        #if DEBUG
        // Screenshots: a made-up server, shown as synced (-essaiEtat "ok 2 1 9:38").
        if let e = UserDefaults.standard.string(forKey: "essaiEtat") { etat = e; return }
        #endif
        guard !enCours, relance || Date().timeIntervalSince(dernierTour) >= 20 else { return }
        relance = false
        enCours = true
        dernierTour = Date()
        let r: Result<Synchro.Rapport, Error> = await Task.detached(priority: .utility) {
            do { return .success(try await Synchro.tour(m)) } catch { return .failure(error) }
        }.value
        enCours = false
        switch r {
        case .success(let rap):
            if rap.appliques > 0 { applique() }
            if rap.pairs == 0 {
                etat = "searching"
            } else if rap.joints == 0, let e = rap.erreur {
                etat = "err \(e)"
            } else {
                let c = Calendar.current.dateComponents([.hour, .minute], from: Date())
                etat = "ok \(rap.joints) \(rap.pairs) \(deuxChiffres(c.hour!)):\(deuxChiffres(c.minute!))"
            }
        case .failure(let e):
            etat = "err \(e.localizedDescription)"
        }
    }

    /// Pull (and push) now.
    func maintenant() { relance = true }
}
