import SwiftUI

private let basePartage = "https://calepinnote.net/n/#"

func invitation(_ url: String) -> String? {
    for prefixe in [basePartage, "calepin://shared/#"] where url.hasPrefix(prefixe) {
        let cle = String(url.dropFirst(prefixe.count))
        if cle.utf8.count == 43 && cle.range(of: "^[a-zA-Z0-9_-]{43}$", options: .regularExpression) != nil { return cle }
    }
    return nil
}

struct CiblePartage: Identifiable {
    let id = UUID()
    var note: Note?
    var invite: String?
}

private struct Lien: Codable, Identifiable {
    var id: String { invite }
    let invite: String
    let key: String
    let source: String
    var name: String
    var title: String
}

private struct Registre: Codable {
    var kind = "shares-v1"
    var links: [Lien]
    var revoked: Set<String>
    var name: String?
    var named: Int64?
}

private struct Ajout: Decodable, Identifiable {
    let id: Int
    let name: String
    let text: String
    let color: Int
}

private struct Copie: Decodable {
    let mine: Bool
    let mode: String
    let title: String
    let body: String
    let name: String
    let posts: [Ajout]
    var legende: [Ajout] {
        var vus: Set<Int> = [0]
        return posts.filter { vus.insert($0.color).inserted }
    }
}

@MainActor @Observable
final class Partages {
    static let shared = Partages()
    static func nommer(_ nom: String) {
        let prefs = UserDefaults.standard
        guard prefs.string(forKey: "share_name") != nom else { return }
        prefs.set(nom, forKey: "share_name")
        prefs.set(Int64(Date().timeIntervalSince1970 * 1000), forKey: "share_named")
    }
    var destination: CiblePartage?
    fileprivate var liens: [Lien] = {
        guard let d = UserDefaults.standard.data(forKey: "share_links") else { return [] }
        return (try? JSONDecoder().decode([Lien].self, from: d)) ?? []
    }() {
        didSet { UserDefaults.standard.set(try? JSONEncoder().encode(liens), forKey: "share_links") }
    }
    let auteur: String = {
        if let id = UserDefaults.standard.string(forKey: "share_author") { return id }
        let id = UUID().uuidString
        UserDefaults.standard.set(id, forKey: "share_author")
        return id
    }()

    var nombre: Int { liens.count }
    func partagee(_ id: String) -> Bool { liens.contains { $0.source == id } }
    func consulter(_ id: String) { afficher(invite: liens.first { $0.source == id }?.invite) }

    func afficher(note: Note? = nil, invite: String? = nil) {
        destination = CiblePartage(note: note, invite: invite)
    }

    private var retires = Set(UserDefaults.standard.stringArray(forKey: "share_revoked") ?? []) {
        didSet { UserDefaults.standard.set(Array(retires), forKey: "share_revoked") }
    }

    fileprivate func retirer(_ invite: String) {
        guard liens.contains(where: { $0.invite == invite }) else { return }
        retires.insert(invite)
        liens.removeAll { $0.invite == invite }
    }

    // Read and merge on the main actor so a concurrent local edit is never lost.
    func recevoir(_ c: Coffre, _ blob: String) throws -> String? {
        let distant = try JSONDecoder().decode(Registre.self, from: c.ouvrir(blob))
        func valide(_ s: String) -> Bool { invitation(basePartage + s) != nil }
        guard distant.kind == "shares-v1", distant.revoked.allSatisfy(valide),
              distant.links.allSatisfy({ valide($0.invite) && valide($0.key)
                  && ($0.key == $0.invite) == $0.source.isEmpty }) else { return nil }
        let prefs = UserDefaults.standard
        var nom = prefs.string(forKey: "share_name") ?? ""
        var date = (prefs.object(forKey: "share_named") as? NSNumber)?.int64Value ?? (nom.isEmpty ? 0 : 1)
        let autre = distant.name ?? ""
        let stamp = distant.named ?? 0
        if stamp > 0 && autre.unicodeScalars.count <= 40 && autre.rangeOfCharacter(from: .controlCharacters) == nil
            && (stamp > date || (stamp == date && nom.utf8.lexicographicallyPrecedes(autre.utf8))) {
            nom = autre
            date = stamp
            prefs.set(nom, forKey: "share_name")
            prefs.set(date, forKey: "share_named")
        }
        if !distant.revoked.isSubset(of: retires) { retires.formUnion(distant.revoked) }
        var resultat = liens.filter { !retires.contains($0.invite) }
        var change = resultat.count != liens.count
        for l in distant.links where !retires.contains(l.invite) {
            if let i = resultat.firstIndex(where: { $0.invite == l.invite }) {
                if resultat[i].key == l.invite && l.key != l.invite { resultat[i] = l; change = true }
            } else { resultat.append(l); change = true }
        }
        if change { liens = resultat }
        guard date > stamp || nom != autre || !retires.isSubset(of: distant.revoked) || liens.contains(where: { l in
            !distant.links.contains { $0.invite == l.invite && (l.key == l.invite || $0.key == l.key) }
        }) else { return nil }
        return try c.sceller(JSONEncoder().encode(Registre(links: liens, revoked: retires, name: nom, named: date)))
    }

    fileprivate func retenir(_ lien: Lien) {
        guard !retires.contains(lien.invite) else { return }
        if let i = liens.firstIndex(where: { $0.id == lien.id }) {
            if liens[i].key != lien.invite && lien.key == lien.invite { return }
            if liens[i].key != lien.key || liens[i].title != lien.title || liens[i].name != lien.name { liens[i] = lien }
        } else { liens.insert(lien, at: 0) }
    }
}

private struct FeuilleLien: UIViewControllerRepresentable {
    let url: URL
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }
    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

private struct Acces: Decodable { let invite: String; let key: String }

struct EcranPartage: View {
    let cible: CiblePartage
    @State private var partages = Partages.shared
    @AppStorage("share_name") private var nomEnregistre = ""
    @State private var nom = UserDefaults.standard.string(forKey: "share_name") ?? ""
    @State private var inviteCree: String?
    @State private var page: Copie?
    @State private var erreur = ""
    @State private var texte = ""
    @State private var nonce = UUID()
    @State private var occupe = false
    @State private var disparu = false
    @State private var confirmer = false
    @State private var envoyer = false

    private var lien: Lien? {
        guard let cle = inviteCree ?? cible.invite else { return nil }
        return partages.liens.first { $0.invite == cle } ?? Lien(invite: cle, key: cle, source: "", name: "", title: "")
    }

    private func encre(_ numero: Int) -> Color {
        let palette: [UInt32] = Apparence.shared.theme == .clair
            ? [0x1656a6,0xa2400d,0x156559,0x73369d,0x805700,0x963566]
            : [0x9bccff,0xffbd8b,0x91e6cc,0xd6b2ff,0xffd66a,0xffaccb]
        return Color(hex: palette[numero == 0 ? 0 : 1+(numero-1)%5])
    }

    private var auteur: String { nom.trimmingCharacters(in: .whitespacesAndNewlines) }

    @MainActor private func agir(_ op: String, mode: String = "", id: Int = 0) async {
        guard !occupe, !disparu, !auteur.isEmpty else { return }
        guard auteur.count <= 40 else { erreur = fe("Nom trop long", "Name too long"); return }
        occupe = true
        defer { occupe = false }
        if op != "read" || page == nil { Partages.nommer(auteur) }
        var req: [String: Any] = ["op":op]
        if op != "read" { req["name"] = auteur }
        req["key"] = lien?.key
        switch op {
        case "create", "update":
            guard let note = op == "create" ? cible.note : Depot.shared.note(lien?.source) else {
                erreur = fe("Note originale introuvable.", "Original note unavailable."); return
            }
            guard !Secrets.detecter(note.body).contains(where: { $0.genre == .motDePasse && note.secretsYes.contains(Secrets.empreinte($0.valeur)) }) else {
                erreur = fe("Retire les mots de passe avant de partager.", "Remove passwords before sharing."); return
            }
            req["mode"] = mode
            req["title"] = note.title
            req["body"] = note.body
        case "append":
            guard !texte.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
            req["text"] = texte
            req["author"] = partages.auteur
            req["nonce"] = nonce.uuidString
        case "remove": req["id"] = id
        default: break
        }
        do {
            var request = URLRequest(url: URL(string: "https://calepinnote.net/api")!, timeoutInterval: 15)
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try JSONSerialization.data(withJSONObject: req)
            let (data, response) = try await URLSession.shared.data(for: request)
            let code = (response as? HTTPURLResponse)?.statusCode
            if code == 404 {
                if let invite = lien?.invite { partages.retirer(invite) }
                disparu = true
                page = nil
                erreur = fe("Lien invalide ou partage arrêté.", "Invalid link or sharing stopped.")
                return
            }
            guard code == 200 else {
                erreur = fe("Demande refusée. Vérifie le nom et le texte.", "Request declined. Check name and text.")
                return
            }
            erreur = ""
            if op == "create", let n = cible.note {
                let acces = try JSONDecoder().decode(Acces.self, from: data)
                partages.retenir(Lien(invite: acces.invite, key: acces.key, source: n.id, name: auteur, title: n.title))
                inviteCree = acces.invite
                envoyer = true
            } else if var l = lien {
                if op == "revoke" {
                    partages.retirer(l.invite)
                    partages.afficher()
                    return
                }
                let resultat = try JSONDecoder().decode(Copie.self, from: data)
                l.title = resultat.title
                l.name = resultat.name
                partages.retenir(l)
                page = resultat
                if op == "append", texte == req["text"] as? String { texte = ""; nonce = UUID() }
            }
        } catch {
            if !Task.isCancelled { erreur = fe("Connexion impossible. Réessaie.", "Unable to connect. Try again.") }
        }
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if !erreur.isEmpty { Text(erreur).foregroundStyle(P.texte) }
                    if !disparu {
                        if let page { notePartagee(page) }
                        else if cible.note != nil || lien != nil { invitationView }
                        else { liste }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(18)
                .disabled(occupe)
            }
            .background(P.fil)
            .foregroundStyle(P.texte)
            .navigationTitle(fe("Notes partagées", "Shared notes"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    if lien != nil || cible.note != nil {
                        Button(fe("Liste", "List")) { partages.afficher() }.disabled(occupe)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(fe("Fermer", "Close")) { partages.destination = nil }.disabled(occupe)
                }
            }
            .sheet(isPresented: $envoyer) {
                if let lien, let url = URL(string: basePartage + lien.invite) { FeuilleLien(url: url) }
            }
        }
        .onChange(of: nomEnregistre) { ancien, nouveau in
            if nom == ancien {
                nom = nouveau
                if lien != nil && page == nil && !nouveau.isEmpty { Task { await agir("read") } }
            }
        }
        .interactiveDismissDisabled(occupe)
        .task(id: lien?.invite) {
            guard lien != nil else { return }
            if !auteur.isEmpty { await agir("read") }
            while !Task.isCancelled && !disparu {
                do { try await Task.sleep(for: .seconds(6)) } catch { return }
                if page != nil { await agir("read") }
            }
        }
    }

    @ViewBuilder private var liste: some View {
        if partages.liens.isEmpty {
            Text(fe("Partage une note depuis son menu « … ».", "Share a note from its “…” menu."))
        }
        ForEach(partages.liens) { l in
            Button {
                partages.afficher(invite: l.invite)
            } label: {
                VStack(alignment: .leading) {
                    Text(l.title.isEmpty ? fe("Sans titre", "Untitled") : l.title).bold()
                    Text(fe("Par ", "By ") + (l.source.isEmpty ? l.name : fe("moi", "me"))).foregroundStyle(P.textePale)
                }
            }
            Divider()
        }
    }

    @ViewBuilder private var invitationView: some View {
        TextField(fe("Ton nom", "Your name"), text: $nom).textFieldStyle(.roundedBorder)
        if let note = cible.note, lien == nil {
            Text(note.titreAffiche).font(.title2.bold())
            Text(fe("Le titre et le texte seront copiés sur calepinnote.net. Toute personne ayant le lien pourra les lire. Les photos restent privées.",
                    "The title and text will be copied to calepinnote.net. Anyone with the link can read them. Photos stay private."))
            Button(fe("Visionner", "View")) { Task { await agir("create", mode: "read") } }.buttonStyle(.bordered)
            Button(fe("Collaborer · ajouter sans effacer", "Collaborate · add without deleting")) {
                Task { await agir("create", mode: "write") }
            }.buttonStyle(.borderedProminent)
        } else {
            Button(fe("Ouvrir la note", "Open note")) { Task { await agir("read") } }.buttonStyle(.borderedProminent)
        }
    }

    @ViewBuilder private func notePartagee(_ n: Copie) -> some View {
        Text(n.title).font(.title.bold())
        Text("● " + n.name + fe(" · propriétaire", " · owner")).foregroundStyle(encre(0))
        ForEach(n.legende) { p in Text("● " + p.name).foregroundStyle(encre(p.color)) }
        Divider()
        Text(n.body).foregroundStyle(encre(0))
        ForEach(n.posts) { p in
            VStack(alignment: .leading) {
                Text(p.name).font(.caption.bold())
                Text(p.text)
            }.foregroundStyle(encre(p.color))
            if n.mine {
                Button(fe("Retirer cet ajout", "Remove contribution"), role: .destructive) {
                    Task { await agir("remove", id: p.id) }
                }
            }
        }
        if n.mine || n.mode == "write" {
            TextField(fe("Ton ajout", "Your contribution"), text: $texte, axis: .vertical)
                .textFieldStyle(.roundedBorder).onChange(of: texte) { nonce = UUID() }
            Button(fe("Ajouter", "Add")) { Task { await agir("append") } }.buttonStyle(.borderedProminent)
        } else { Text(fe("Lecture seule", "Read only")) }
        if n.mine {
            Button(fe("Partager le lien", "Share link")) { envoyer = true }
            Button(fe("Actualiser depuis ma note", "Update from my note")) { Task { await agir("update") } }
            Button(fe("Arrêter le partage", "Stop sharing"), role: .destructive) { confirmer = true }
                .confirmationDialog(fe("Supprimer la copie partagée ?", "Delete the shared copy?"), isPresented: $confirmer) {
                    Button(fe("Supprimer", "Delete"), role: .destructive) { Task { await agir("revoke") } }
                }
        }
    }
}
