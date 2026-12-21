import Foundation
import Observation

/// The screens of the drawer (the desktop's `View`).
enum Vue: String { case notes, taches, boucles, photos, corbeille, reglages }

/// The note list's filter (the desktop's `Filter`).
enum Filtre: Equatable {
    case archive
    case toutes
    case tag(String)
    case dossier(String)
}

/// The two tabs at the top of the list.
enum Onglet { case notes, echeances }

enum FiltreTaches { case aFaire, faites, toutes }

/// The app's state, read by every screen, and its actions on the store
/// (Android's Depot.kt).
@MainActor
@Observable
final class Depot {
    static let shared = Depot()

    @ObservationIgnored private(set) var m: Magasin!

    // ---- data
    private(set) var archives: [Note] = []
    /// Live notes, pinned first, then most recently modified.
    private(set) var notes: [Note] = []
    private(set) var corbeille: [Note] = []
    /// Live pictures by note id.
    private(set) var images: [String: [ImageInfo]] = [:]
    private(set) var hashtags: [(String, Int)] = []
    /// Every folder with its notes (subfolders included), parents shown too.
    private(set) var dossiers: [(String, Int)] = []
    /// Goes up on every reload (and on changes received by sync).
    private(set) var version = 0

    // ---- navigation
    var vue: Vue = .notes
    /// The clock in the notes list: the list shown as the timeline (months, days, the month scrubber).
    var horloge = false
    var filtre: Filtre = .toutes
    var onglet: Onglet = .notes
    var filtreTaches: FiltreTaches = .aFaire
    var recherche = ""
    var tiroir = false
    /// The open note (shown instead of the list).
    var ouverte: String?
    /// A new note not written yet: saved on its first letter.
    private(set) var brouillon: Note?
    /// The bottom bar's short message.
    var toast: String?
    private(set) var toastNo = 0

    @ObservationIgnored private var demarre = false

    func demarrer(dossier: URL? = nil) {
        if demarre { return }
        demarre = true
        do {
            m = try dossier.map { try Magasin(dossier: $0) } ?? Magasin()
        } catch {
            fatalError("Calepin : \(error)")
        }
        if m.meta("bienvenue") == nil {
            if m.notes().isEmpty { m.enregistrer(Note.nouvelle("Calepin", Langue.anglais ? Depot.bienvenueEn : Depot.bienvenueFr)) }
            m.ecrireMeta("bienvenue", "1")
        }
        recharger()
        appliquerWidgets()
        Synchroniseur.shared.demarrer(m) { [weak self] in self?.recharger() }
    }

    func recharger() {
        let toutes = m.notes().sorted { a, b in a.pinned != b.pinned ? a.pinned : a.modified > b.modified }
        let maintenant = maintenantMs()
        let n = toutes.filter { !$0.archivee(maintenant) }
        archives = toutes.filter { $0.archivee(maintenant) }
        notes = n
        corbeille = m.corbeille()
        images = Dictionary(grouping: m.toutesImages(), by: \.noteId)
        hashtags = m.compteHashtags(n)
        var f: [String: Int] = [:]
        for note in n {
            let parts = note.folder.split(separator: "/").map(String.init).filter { !$0.isEmpty }
            if parts.isEmpty { continue }
            for k in 1...parts.count { f[parts.prefix(k).joined(separator: "/"), default: 0] += 1 }
        }
        dossiers = f.sorted { $0.key.utf16.lexicographicallyPrecedes($1.key.utf16) }.map { ($0.key, $0.value) }
        version += 1
        Widgets.rafraichir()
    }

    func annoncer(_ msg: String) {
        toast = msg
        toastNo += 1
    }

    /// A local change: the server gets it on the next round, now.
    private func change() { Synchroniseur.shared.maintenant() }

    func note(_ id: String?) -> Note? {
        guard let id else { return nil }
        return notes.first { $0.id == id } ?? archives.first { $0.id == id } ?? (brouillon?.id == id ? brouillon : nil)
    }

    /// Opens a note (and the Notes screen).
    func ouvrir(_ id: String) {
        vue = .notes
        ouverte = id
    }

    /// A new note, filed in the current folder (or tagged with the current hashtag).
    func nouvelle() {
        var dossier = "", corps = ""
        if filtre == .archive { filtre = .toutes }
        if case .dossier(let c) = filtre { dossier = c }
        if case .tag(let t) = filtre { corps = "\n\n#\(t)" }
        let n = Note.nouvelle("", corps, dossier)
        brouillon = n
        vue = .notes
        onglet = .notes
        ouverte = n.id
    }

    func archiver(_ id: String, _ regle: String) {
        guard var n = m.note(id) ?? (brouillon?.id == id ? brouillon : nil), !n.deleted else { return }
        n.archive = regle
        m.enregistrer(n)
        if brouillon?.id == id { brouillon = nil }
        recharger()
        change()
    }

    /// Saves the open note's title and text (a draft becomes a note on its first letter).
    func enregistrer(_ id: String, _ titre: String, _ corps: String) {
        guard var n = m.note(id) ?? (brouillon?.id == id ? brouillon : nil) else { return }
        if n.title == titre && n.body == corps { return }
        if m.note(id) == nil && titre.estBlanc && corps == n.body { return }
        n.title = titre
        n.body = corps
        m.enregistrer(n)
        if brouillon?.id == id { brouillon = nil }
        recharger()
        change()
    }

    /// Topics of a note become notes of their own, each filed where notes
    /// with the same hashtags live (else in the note's folder), with the
    /// note's password answers. Returns their folders.
    @discardableResult
    func creerSujets(_ noteId: String, _ corps: String, _ sujets: [Analyse.Section]) -> [String] {
        guard let n = m.note(noteId) else { return [] }
        let index = notes.filter { $0.id != noteId }.map { ($0.folder, Analyse.hashtags($0.body)) }
        let dossiers = sujets.map { s -> String in
            let dossier = Analyse.dossierPourTags(index, s.tags) ?? n.folder
            var x = Note.nouvelle(s.titre, Analyse.texteSection(corps, s.lignes), dossier)
            x.secretsYes = n.secretsYes
            x.secretsNo = n.secretsNo
            m.enregistrer(x)
            return dossier
        }
        recharger()
        change()
        return dossiers
    }

    func basculerTache(_ noteId: String, _ ligne: Int) {
        guard var n = m.note(noteId) else { return }
        n.body = Analyse.basculer(n.body, ligne)
        m.enregistrer(n)
        recharger()
        change()
    }

    /// Sends a task to the bottom of its list.
    func tacheAuBas(_ noteId: String, _ ligne: Int) {
        guard var n = m.note(noteId) else { return }
        let corps = Analyse.tacheAuBas(n.body, ligne)
        if corps == n.body { return }
        n.body = corps
        m.enregistrer(n)
        recharger()
        change()
    }

    /// « Non merci » to a total in a note, on this device only (the desktop's `no_total_key`).
    func sansTotal(_ noteId: String) -> Bool { m.meta("total_non:\(noteId)") != nil }

    func refuserTotal(_ noteId: String) {
        m.ecrireMeta("total_non:\(noteId)", "1")
        version += 1
    }

    /// A note from the quick note card.
    func noteRapide(_ texte: String) {
        m.enregistrer(Note.nouvelle("", texte.rogne))
        recharger()
        change()
        annoncer(t("Note enregistrée"))
    }

    /// What was settled from the widgets while the app was away. The note may have
    /// changed since: the line must still say the same thing.
    func appliquerWidgets() {
        for g in Partage.prendreGestes() {
            guard let n = m.note(g.note) else { continue }
            let corps = Secrets.masquer(n.body, n.secretsYes)
            let lignes = g.boucle ? Analyse.boucles(corps).filter { $0.texte == g.texte }.map(\.ligne)
                : Analyse.taches(corps).filter { !$0.faite && $0.texte == g.texte }.map(\.ligne)
            guard let la = lignes.min(by: { abs($0 - g.ligne) < abs($1 - g.ligne) }) else { continue }
            if g.boucle { fermerBoucle(g.note, la) } else { basculerTache(g.note, la) }
        }
    }

    /// The quick note card is shown.
    var noteRapideOuverte = false

    /// A link from a widget or the icon's menu: `calepin://note-rapide`, `echeances`, `boucles`, `note/<id>`.
    func suivre(_ lien: URL) {
        if let cle = invitation(lien.absoluteString) {
            tiroir = false
            Partages.shared.afficher(invite: cle)
            return
        }
        guard lien.scheme == "calepin" else { return }
        tiroir = false
        switch lien.host() {
        case "note-rapide": noteRapideOuverte = true
        case "echeances": ouverte = nil; vue = .notes; onglet = .echeances
        case "boucles": vue = .boucles
        case "note":
            let id = lien.lastPathComponent
            if m.note(id)?.deleted == false { ouvrir(id) }
        default: break
        }
    }

    /// Closes an open loop: « ✓ » at the end of its line.
    func fermerBoucle(_ noteId: String, _ ligne: Int) {
        guard var n = m.note(noteId) else { return }
        n.body = Analyse.fermerBoucle(n.body, ligne)
        m.enregistrer(n)
        recharger()
        change()
        annoncer(t("Boucle fermée"))
    }

    func epingler(_ id: String) {
        guard var n = m.note(id) else { return }
        n.pinned.toggle()
        m.enregistrer(n)
        recharger()
        change()
    }

    func changerDossier(_ id: String, _ dossier: String) {
        guard var n = m.note(id) ?? (brouillon?.id == id ? brouillon : nil) else { return }
        let d = dossier.split(separator: "/").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: "/")
        n.folder = d
        if brouillon?.id == id && m.note(id) == nil {
            brouillon = n
            return
        }
        m.enregistrer(n)
        recharger()
        change()
    }

    func mettreALaCorbeille(_ id: String) {
        if brouillon?.id == id { brouillon = nil }
        if m.note(id) != nil {
            m.supprimer(id)
            annoncer(t("Note mise à la corbeille"))
        }
        if ouverte == id { ouverte = nil }
        recharger()
        change()
    }

    func restaurer(_ id: String) {
        m.restaurer(id)
        annoncer(t("Note restaurée"))
        recharger()
        change()
    }

    func purger(_ id: String) {
        m.purger(id)
        recharger()
        change()
    }

    func viderCorbeille() {
        let k = m.viderCorbeille()
        annoncer(fe("\(k) note(s) supprimée(s)", "\(k) note(s) deleted"))
        recharger()
        change()
    }

    /// The user's answer about a password-looking value (fingerprint kept, never the value).
    func repondreSecret(_ id: String, _ valeur: String, _ motDePasse: Bool) {
        guard var n = m.note(id) else { return }
        let e = Secrets.empreinte(valeur)
        n.secretsYes = n.secretsYes.filter { $0 != e } + (motDePasse ? [e] : [])
        n.secretsNo = n.secretsNo.filter { $0 != e } + (motDePasse ? [] : [e])
        m.enregistrer(n)
        recharger()
        change()
    }

    static let noteTaches = "Tâches"

    /// A task typed in the Tasks screen: added to the « Tâches » note (made if needed).
    func ajouterTache(_ texte: String) {
        var n = m.notes().first { $0.title == Depot.noteTaches && !$0.archivee() } ?? Note.nouvelle(Depot.noteTaches)
        let corps = !n.body.isEmpty && !n.body.hasSuffix("\n") ? n.body + "\n" : n.body
        n.body = corps + "- [ ] \(texte)"
        m.enregistrer(n)
        recharger()
        change()
    }

    /// Adds a picture to a note: stored, and referenced by a `![photo](calepin:<id>)` line.
    func ajouterImage(_ noteId: String, _ octets: Data, _ titre: String, _ corps: String) -> String? {
        // A draft is written first: the picture needs its note.
        var n: Note
        if let x = m.note(noteId) {
            n = x
        } else if var b = brouillon, b.id == noteId {
            b.title = titre
            b.body = corps
            n = m.enregistrer(b)
            brouillon = nil
        } else {
            return nil
        }
        guard let info = m.ajouterImage(n.id, octets) else {
            annoncer(t("Image illisible"))
            return nil
        }
        let sep = corps.isEmpty || corps.hasSuffix("\n") ? "" : "\n"
        let nouveau = "\(corps)\(sep)![photo](calepin:\(info.id))\n"
        n.title = titre
        n.body = nouveau
        m.enregistrer(n)
        recharger()
        change()
        return nouveau
    }

    func mettreAJourImage(_ info: ImageInfo) {
        var i = info
        i.modified = max(maintenantMs(), info.modified + 1)
        m.poserImage(i)
        recharger()
        change()
    }

    // ---- sync settings

    /// Pairs with the Calepin server (its address and 6-digit code), as in Jasette.
    func jumeler(_ adresse: String, _ code: String, fait: @escaping () -> Void) {
        let a = adresse.trimmingCharacters(in: .whitespacesAndNewlines)
        if a.isEmpty { return annoncer(t("Écris d'abord l'adresse du serveur")) }
        annoncer(t("Jumelage…"))
        let m = self.m!
        Task {
            do {
                try await Synchro.jumeler(m, a, code)
                fait()
                Synchroniseur.shared.maintenant()
                annoncer(t("Jumelé : synchro en cours"))
                version += 1
            } catch {
                annoncer(error.localizedDescription)
            }
        }
    }

    /// Leaves the server (the notes stay on the phone).
    func dejumeler() {
        Synchro.quitter(m)
        Synchro.ecrirePairs(m, [])
        version += 1
    }

    static let bienvenueFr = "Bienvenue dans Calepin! #bienvenue\n\nCe qu'il fait tout seul :\n- écris une liste n'importe comment et il propose d'en faire des tâches\n- un mot de passe dans une note? Il te demande, puis le cache\n- les dates des tâches (« demain 17h », « vendredi ») vont dans Échéances\n\n- [ ] Jumeler avec le serveur Calepin (Réglages)\n- [ ] Écrire ma première note demain 9h\n"
    static let bienvenueEn = "Welcome to Calepin! #welcome\n\nWhat it does on its own:\n- write a list any way you like and it offers to turn it into tasks\n- a password in a note? It asks, then hides it\n- dates in tasks (“tomorrow 5pm”, “friday”) go to Due\n\n- [ ] Pair with the Calepin server (Settings)\n- [ ] Write my first note tomorrow 9am\n"
}
