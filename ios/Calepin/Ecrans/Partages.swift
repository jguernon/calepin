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
    var key: String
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
    let active: Int?
    var seats: Int?
    var used: Int?
    var legende: [Ajout] {
        var vus: Set<Int> = [0]
        return posts.filter { vus.insert($0.color).inserted }
    }
}

@MainActor @Observable
final class Partages {
    static let shared = Partages()
    fileprivate var apercus: [String: String] = [:]
    func apercu(_ id: String) -> String? {
        liens.first { !$0.source.isEmpty && $0.source == id }.flatMap { apercus[$0.invite] }
    }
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
        didSet {
            UserDefaults.standard.set(try? JSONEncoder().encode(liens), forKey: "share_links")
            Synchroniseur.shared.maintenant()
        }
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
                  && ($0.source.isEmpty || $0.key != $0.invite) }) else { return nil }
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
                if (resultat[i].key == l.invite && l.key != l.invite) || (resultat[i].source.isEmpty && !l.source.isEmpty) { resultat[i] = l; change = true }
            } else { resultat.append(l); change = true }
        }
        if change { liens = resultat }
        guard date > stamp || nom != autre || !retires.isSubset(of: distant.revoked) || liens.contains(where: { l in
            !distant.links.contains { $0.invite == l.invite && (l.key == l.invite || $0.key == l.key || (l.source.isEmpty && !$0.source.isEmpty)) }
        }) else { return nil }
        return try c.sceller(JSONEncoder().encode(Registre(links: liens, revoked: retires, name: nom, named: date)))
    }

    fileprivate func retenir(_ lien: Lien) {
        guard !retires.contains(lien.invite) else { return }
        if let i = liens.firstIndex(where: { $0.id == lien.id }) {
            if !liens[i].source.isEmpty && lien.source.isEmpty { return }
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

private struct InvitationPartage: Decodable, Identifiable {
    let invite: String
    let seats: Int
    let used: Int
    var id: String { invite }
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
    @State private var edition = Edition(.nouvelle(), partage: true)
    private var texte: String { edition.corps }
    @State private var session = UUID().uuidString
    @State private var modifie = false
    private var cleBrouillon: String { "share_draft:" + (lien?.invite ?? "") }
    @State private var occupe = false
    @State private var disparu = false
    @State private var confirmer = false
    @State private var invitationAEnvoyer: InvitationPartage?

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

    @MainActor private func agir(_ op: String, mode: String = "", id: Int = 0, nouvelle: Bool = false, tache: Analyse.Tache? = nil, suppression: (String, String)? = nil) async {
        guard !occupe, !disparu, !auteur.isEmpty else { return }
        guard auteur.count <= 40 else { erreur = fe("Nom trop long", "Name too long"); return }
        occupe = true
        defer { occupe = false }
        if op != "read" || page == nil { Partages.nommer(auteur) }
        var req: [String: Any] = ["op":op]
        req["name"] = auteur
        if op == "invite" {
            req["first"] = lien?.invite
            req["additional"] = nouvelle
            req["expected"] = page?.seats
        }
        if let l = lien, l.source.isEmpty {
            let prefs = UserDefaults.standard
            let id = "seat:" + l.invite
            let token = l.key != l.invite ? l.key : prefs.string(forKey: id)
                ?? String((UUID().uuidString + UUID().uuidString).replacingOccurrences(of: "-", with: "").prefix(43))
            prefs.set(token, forKey: id)
            req["key"] = l.invite
            req["proof"] = token
        } else { req["key"] = lien?.key }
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
        case "read", "write", "task", "erase":
            if let (avant, apres) = suppression {
                req["post"] = id
                req["before"] = avant
                req["text"] = apres
            }
            if let tache {
                req["post"] = id
                req["line"] = tache.ligne
                req["label"] = tache.texte
                req["done"] = !tache.faite
            }
            if op == "write" { req["text"] = texte }
            req["author"] = partages.auteur
            req["session"] = session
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
            if code == 409 {
                erreur = fe("Cette invitation est déjà utilisée. Demande un nouveau lien au propriétaire.",
                            "This invitation has already been used. Ask the owner for a new link.")
                disparu = true
                page = nil
                return
            }
            if code == 404 {
                if let invite = lien?.invite { partages.retirer(invite) }
                disparu = true
                page = nil
                erreur = fe("Lien invalide ou partage arrêté.", "Invalid link or sharing stopped.")
                return
            }
            if code == 412 {
                erreur = fe("Le texte a changé. Sélectionne-le à nouveau.", "Text changed. Select it again.")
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
                invitationAEnvoyer = InvitationPartage(invite: acces.invite, seats: 1, used: 0)
            } else if op == "invite" {
                let rep = try JSONDecoder().decode(InvitationPartage.self, from: data)
                page?.seats = rep.seats
                page?.used = rep.used
                invitationAEnvoyer = rep
            } else if var l = lien {
                if op == "revoke" {
                    UserDefaults.standard.removeObject(forKey: cleBrouillon)
                    partages.retirer(l.invite)
                    partages.afficher()
                    return
                }
                let resultat = try JSONDecoder().decode(Copie.self, from: data)
                if let proof = req["proof"] as? String { l.key = proof }
                l.title = resultat.title
                l.name = resultat.name
                partages.retenir(l)
                if !modifie && page?.active != nil && resultat.active == nil { edition.recevoir("") }
                page = resultat
                partages.apercus[l.invite] = ([resultat.body] + resultat.posts.map(\.text)).joined(separator: "\n")
                if !modifie, let actif = resultat.posts.first(where: { $0.id == resultat.active }) {
                    edition.recevoir(actif.text)
                }
                if op == "write", texte == req["text"] as? String {
                    modifie = false
                    UserDefaults.standard.removeObject(forKey: cleBrouillon)
                }
            }
        } catch {
            if !Task.isCancelled { erreur = fe("Connexion impossible. Réessaie.", "Unable to connect. Try again.") }
        }
    }

    private func fermer(liste: Bool, original: String? = nil) {
        Task {
            if modifie && page != nil && erreur.isEmpty { await agir("write") }
            if !modifie || !erreur.isEmpty || disparu {
                if liste { partages.afficher() } else { partages.destination = nil }
                if let original { Depot.shared.ouvrir(original) }
            }
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            BarreHaut(gauche: AnyView(IconeBouton(icone: Icone.retour, description: t("Retour"), taille: 22) {
                fermer(liste: lien != nil)
            })) {
                Text(fe("Notes partagées", "Shared notes"))
                    .font(P.police(22, weight: .bold)).foregroundStyle(P.texteFort).lineLimit(1)
            } actions: { EmptyView() }
            .disabled(occupe)

            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if !erreur.isEmpty { Text(erreur).foregroundStyle(P.texte) }
                    if !disparu {
                        if let page { notePartagee(page) }
                        else if lien != nil && !nomEnregistre.isEmpty && erreur.isEmpty { ProgressView() }
                        else if cible.note != nil || lien != nil { invitationView }
                        else { liste }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(cible.note == nil && lien == nil ? 14 : 18)
                .disabled(occupe && page == nil)
            }
            .safeAreaInset(edge: .bottom, spacing: 0) { BarreScore() }
            .background(P.fil)
            .foregroundStyle(P.texte)
            .sheet(item: $invitationAEnvoyer) { partage in
                if let url = URL(string: basePartage + partage.invite) { FeuilleLien(url: url) }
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
            Synchroniseur.shared.maintenant()
            guard lien != nil else { return }
            if let draft = UserDefaults.standard.dictionary(forKey: cleBrouillon),
               let id = draft["session"] as? String, let text = draft["text"] as? String {
                session = id
                edition.recevoir(text)
                modifie = true
            }
            if !auteur.isEmpty { await agir("read") }
            var tours = 0
            while !Task.isCancelled && !disparu {
                do { try await Task.sleep(for: .seconds(1)) } catch { return }
                guard page != nil && !confirmer else { continue }
                tours += 1
                if modifie && (erreur.isEmpty || tours >= 6) {
                    await agir("write")
                    tours = 0
                } else if tours >= 6 {
                    await agir("read")
                    tours = 0
                }
            }
        }
    }

    @ViewBuilder private var liste: some View {
        if partages.liens.isEmpty {
            Text(fe("Partage une note depuis son menu « … ».", "Share a note from its “…” menu."))
        }
        VStack(spacing: 6) {
            ForEach(partages.liens) { l in
                let source = Depot.shared.note(l.source)
                let auteur = l.source.isEmpty ? l.name : fe("moi", "me")
                CarteNote(n: source ?? Note.nouvelle(l.title, partages.apercus[l.invite] ?? ""),
                          partage: fe("Partagée par ", "Shared by ") + auteur,
                          dateVisible: source != nil, ouvrir: { partages.afficher(invite: l.invite) })
            }
        }
    }

    @ViewBuilder private var invitationView: some View {
        if nomEnregistre.isEmpty || !erreur.isEmpty {
            TextField(fe("Ton nom", "Your name"), text: $nom).textFieldStyle(.roundedBorder)
        }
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
        if n.mine {
            HStack {
                Button { Task { await agir("invite") } } label: {
                    Label(fe("Inviter", "Invite"), systemImage: "person.badge.plus")
                }.disabled(occupe)
                Spacer()
                Button(fe("Arrêter le partage", "Stop sharing"), role: .destructive) { confirmer = true }
                    .disabled(occupe)
                    .alert(fe("Arrêter le partage ?", "Stop sharing?"), isPresented: $confirmer) {
                        Button(fe("Annuler", "Cancel"), role: .cancel) {}
                        Button(fe("Arrêter le partage", "Stop sharing"), role: .destructive) {
                            Task { await agir("revoke") }
                        }
                    } message: {
                        Text(fe("Le lien, la copie et les contributions seront supprimés. La note originale sera conservée.",
                                "The link, copy and contributions will be deleted. The original note will be kept."))
                    }
            }
            HStack {
                Text("\(n.used ?? 0) / \(n.seats ?? 1) " + ((n.seats ?? 1) == 1 ? fe("place occupée", "seat used") : fe("places occupées", "seats used"))).font(.caption)
                Spacer()
                if (n.used ?? 0) < (n.seats ?? 1) {
                    Button(fe("+ Nouvelle place", "+ New seat")) { Task { await agir("invite", nouvelle: true) } }
                        .disabled(occupe)
                }
            }
            Divider().padding(.bottom, 4)
        }
        Text(n.title).font(.title.bold())
        Text("● " + n.name + fe(" · propriétaire", " · owner")).foregroundStyle(encre(0))
        ForEach(n.legende) { p in Text("● " + p.name).foregroundStyle(encre(p.color)) }
        Divider()
        if n.mine, let source = lien?.source, Depot.shared.note(source) != nil {
            Button(fe("Original privé", "Private original")) { fermer(liste: false, original: source) }.disabled(occupe)
        }
        let taches = listeTaches(n)
        if !taches.isEmpty {
            let faites = taches.filter { $0.tache.faite }.count
            Segments {
                Segment(icone: Icone.carnet, libelle: t("Note"), choisi: !edition.vueTaches) { edition.vueTaches = false }
                Segment(icone: Icone.taches, libelle: fe("Tâches ", "Tasks ") + "\(faites)/\(taches.count)", choisi: edition.vueTaches) {
                    edition.vueTaches = true
                }
            }
        }
        if edition.vueTaches && !taches.isEmpty {
            ForEach(taches) { ligne in
                RangeeTache(tache: ligne.tache, auBas: {}) {
                    Task { await agir("task", id: ligne.post, tache: ligne.tache) }
                }.rangee
                .overlay(alignment: .leading) { encre(ligne.couleur).frame(width: 2) }
                .disabled(occupe || modifie || ligne.post < 0 || (!n.mine && n.mode != "write"))
            }
        } else { editeurPartage(n) }
    }

    private struct Ligne: Identifiable {
        let post: Int
        let couleur: Int
        let tache: Analyse.Tache
        var id: String { "\(post)-\(tache.ligne)" }
    }

    private func listeTaches(_ n: Copie) -> [Ligne] {
        var resultat: [Ligne] = []
        func ajouter(_ post: Int, _ couleur: Int, _ bloc: String) {
            resultat += Analyse.taches(bloc).map { Ligne(post: post, couleur: couleur, tache: $0) }
        }
        ajouter(0, 0, n.body)
        for p in n.posts { ajouter(p.id, p.color, p.id == n.active ? texte : p.text) }
        if n.active == nil { ajouter(-1, n.mine ? 0 : n.legende.count + 1, texte) }
        return resultat
    }

    @ViewBuilder private func bloc(_ n: Copie, _ id: Int, _ contenu: String, _ couleur: Int) -> some View {
        if n.mine {
            TexteProprietaire(texte: contenu, couleur: UIColor(encre(couleur))) { apres in
                Task {
                    while occupe { try await Task.sleep(for: .milliseconds(50)) }
                    await agir("erase", id: id, suppression: (contenu, apres))
                }
            }
        } else { Text(contenu).foregroundStyle(encre(couleur)) }
    }

    @ViewBuilder private func editeurPartage(_ n: Copie) -> some View {
        let index = n.posts.firstIndex { $0.id == n.active } ?? n.posts.count
        let couleur = n.posts.first { $0.id == n.active }?.color ?? (n.mine ? 0 : n.legende.count + 1)
        VStack(alignment: .leading, spacing: 2) {
            if !n.body.isEmpty { bloc(n, 0, n.body, 0) }
            ForEach(Array(n.posts.prefix(index))) { p in bloc(n, p.id, p.text, p.color) }
            if n.mine || n.mode == "write" {
                EditeurNote(edition: edition, secretsOui: [], secretsNon: [], taille: edition.taille,
                            teinte: UIColor(encre(couleur)), contribution: { valeur in
                    modifie = true
                    UserDefaults.standard.set(["text":valeur,"session":session], forKey: cleBrouillon)
                }, revelerCodes: true)
                .frame(minHeight: index + 1 >= n.posts.count ? 220 : 30, alignment: .topLeading)
            } else { Text(fe("Lecture seule", "Read only")).font(.caption) }
            ForEach(Array(n.posts.dropFirst(index + 1))) { p in bloc(n, p.id, p.text, p.color) }
        }
        .font(.body)
    }
}

private struct TexteProprietaire: UIViewRepresentable {
    let texte: String
    let couleur: UIColor
    let effacer: (String) -> Void

    final class Selection: NSObject, UITextViewDelegate {
        var action: ((String) -> Void)?
        func textView(_ textView: UITextView, editMenuForTextIn range: NSRange,
                      suggestedActions: [UIMenuElement]) -> UIMenu? {
            guard range.length > 0, let texte = textView.text, let selection = Range(range, in: texte),
                  let action else { return nil }
            let suppression = UIAction(title: fe("Effacer", "Erase"), attributes: .destructive) { _ in
                action(texte.replacingCharacters(in: selection, with: ""))
            }
            return UIMenu(children: [suppression] + suggestedActions)
        }
    }
    func makeCoordinator() -> Selection { Selection() }
    func makeUIView(context: Context) -> UITextView {
        let vue = UITextView()
        vue.isEditable = false
        vue.isSelectable = true
        vue.isScrollEnabled = false
        vue.textContainerInset = .zero
        vue.textContainer.lineFragmentPadding = 0
        vue.backgroundColor = .clear
        vue.font = .preferredFont(forTextStyle: .body)
        vue.adjustsFontForContentSizeCategory = true
        vue.delegate = context.coordinator
        return vue
    }
    func updateUIView(_ vue: UITextView, context: Context) {
        context.coordinator.action = effacer
        if vue.text != texte { vue.text = texte }
        vue.textColor = couleur
    }
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UITextView, context: Context) -> CGSize? {
        guard let width = proposal.width else { return nil }
        return uiView.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
    }
}
