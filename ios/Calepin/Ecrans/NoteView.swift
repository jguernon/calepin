import PhotosUI
import SwiftUI

/// The open note's text being edited (saved 500 ms after the last keystroke, as the desktop).
@MainActor
@Observable
final class Edition {
    let id: String
    var titre: String
    var corps: String
    var sale = false
    /// The note's tasks instead of its text.
    var vueTaches = false
    /// « Modifier les codes »: the passwords shown and editable (no pills, no copy) until hidden again or another note.
    var revelerCodes = false
    /// A new note: the text takes the keyboard.
    let nouvelle: Bool
    /// Goes up when the text is replaced from outside the editor (toggle, conversion, sync).
    private(set) var remplacements = 0
    /// Where the cursor goes with the next replacement (UTF-16), and whether the text takes the keyboard.
    @ObservationIgnored var curseur: Int?
    @ObservationIgnored var prendreClavier = false
    /// Where the cursor is, and whether a word is being composed (no replacement then).
    @ObservationIgnored var selection = 0
    /// How much is selected from there (UTF-16).
    @ObservationIgnored var choisis = 0
    @ObservationIgnored var compose = false
    /// The text's size in this note (two fingers change it).
    var taille: Int
    /// The text before its totals were last updated: going back to it stands.
    @ObservationIgnored private var avantTotaux: String?
    @ObservationIgnored private var minuterie: Task<Void, Never>?
    /// Topics set aside with « Plus tard » (the desktop's split_key): they come back once the topics change.
    var pucesEcartees: Set<Int> = []

    var totalPropose: Int? {
        _ = Depot.shared.version
        return Depot.shared.sansTotal(id) ? nil : Totaux.proposer(corps)
    }

    var pucesProposees: Range<Int>? {
        let comptees = Totaux.comptees(corps)
        return Analyse.suitesDePuces(corps).first { !pucesEcartees.contains($0.lowerBound) && comptees.isDisjoint(with: $0) }
    }

    func archiveProposee(_ note: Note) -> Bool {
        note.archive.isEmpty && !note.pinned && suggererArchive(titre, corps)
    }

    var sujetsEcartes: Set<String> = []
    /// The split banner waits a little after opening (the cut lines show right away).
    var banniereSujets = false

    let partage: Bool

    init(_ n: Note, partage: Bool = false) {
        self.partage = partage
        id = n.id
        titre = n.title
        corps = n.body
        taille = TailleTexte.shared.de(n.id, Depot.shared.m)
        nouvelle = !partage && n.title.isEmpty && Depot.shared.m.note(n.id) == nil
        #if DEBUG
        vueTaches = Essai.tachesNote
        #endif
    }

    func recevoir(_ texte: String) {
        guard partage, texte != corps else { return }
        corps = texte
        remplacements += 1
    }

    func enregistrer() {
        guard !partage else { return }
        minuterie?.cancel()
        guard sale else { return }
        sale = false
        Depot.shared.enregistrer(id, titre, corps)
    }

    /// Typed: saved 500 ms after the last change.
    func modifie() {
        guard !partage else { return }
        sale = true
        minuterie?.cancel()
        minuterie = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 500_000_000)
            if !Task.isCancelled {
                self?.enregistrer()
                self?.rafraichirTotaux()
            }
        }
    }

    /// Brings the totals up to date once typing pauses: the cursor stays where it was.
    func rafraichirTotaux() {
        guard !compose, corps != avantTotaux, let apres = Totaux.rafraichir(corps, Langue.anglais) else { return }
        let a = Array(corps.utf16), b = Array(apres.utf16)
        var debut = 0
        while debut < min(a.count, b.count), a[debut] == b[debut] { debut += 1 }
        var queue = 0
        while queue < min(a.count, b.count) - debut, a[a.count - 1 - queue] == b[b.count - 1 - queue] { queue += 1 }
        curseur = selection <= debut ? selection : selection >= a.count - queue ? b.count - (a.count - selection) : debut
        avantTotaux = corps
        remplacer(apres)
    }

    /// « Ajouter le total »: under the amounts, the cursor on the empty line between them.
    func ajouterTotal(_ liste: Int) {
        guard let (texte, ligne) = Totaux.ajouter(corps, liste, Langue.anglais) else { return }
        curseur = texte.components(separatedBy: "\n").prefix(ligne).reduce(0) { $0 + $1.longueur + 1 }
        prendreClavier = true
        remplacer(texte)
    }

    /// The Σ button: a total under the amounts, even after a « Non merci ».
    func boutonTotal() {
        let ligne = (corps as NSString).substring(to: min(selection, corps.longueur)).components(separatedBy: "\n").count - 1
        if let liste = Totaux.aAdditionner(corps, ligne) {
            vueTaches = false
            ajouterTotal(liste)
        } else {
            let deja = corps.components(separatedBy: "\n").contains(where: Totaux.estTotal)
            Depot.shared.annoncer(t(deja ? "Le total est déjà là : il se met à jour tout seul" : "Aucun montant à additionner"))
        }
    }

    /// The list button: the selection, the bullets or the paragraph become tasks.
    func boutonListe() {
        let ns = corps as NSString
        let debut = min(selection, ns.length)
        var fin = min(selection + choisis, ns.length)
        let choisi = fin > debut
        // A selection that stops at the start of a line doesn't take that line.
        if choisi && ns.character(at: fin - 1) == 10 { fin -= 1 }
        func ligne(_ a: Int) -> Int { ns.substring(to: a).components(separatedBy: "\n").count - 1 }
        guard let (texte, caseNeuve) = Analyse.mettreEnTaches(corps, ligne(debut), ligne(max(debut, fin)), choisi: choisi) else {
            Depot.shared.annoncer(t("Rien à mettre en liste"))
            return
        }
        if let caseNeuve {
            vueTaches = false
            curseur = texte.components(separatedBy: "\n").prefix(caseNeuve + 1).reduce(0) { $0 + $1.longueur + 1 } - 1
            prendreClavier = true
        } else {
            Depot.shared.annoncer(t("Transformé en tâches"))
        }
        remplacer(texte)
    }

    /// The scissors button: the selection becomes a note of its own; without one, the note is split
    /// by topic, even after a « Plus tard ».
    func boutonCiseaux() {
        let ns = corps as NSString
        let debut = min(selection, ns.length)
        var fin = min(selection + choisis, ns.length)
        if fin > debut {
            // A selection that stops at the start of a line doesn't take that line.
            if ns.character(at: fin - 1) == 10 { fin -= 1 }
            func ligne(_ a: Int) -> Int { ns.substring(to: a).components(separatedBy: "\n").count - 1 }
            if let sec = Analyse.decouper(corps, ligne(debut), ligne(max(debut, fin))) {
                couper(sec)
            } else {
                Depot.shared.annoncer(t("Sélectionne une partie de la note, pas toute la note"))
            }
        } else if let sujets = Analyse.suggestionSeparer(corps) {
            separerTout(sujets)
        } else {
            Depot.shared.annoncer(t("Un seul sujet : sélectionne le passage à séparer"))
        }
    }

    func cleSujets(_ s: [Analyse.Section]) -> String { s.map(\.titre).joined(separator: "\u{1f}") }

    /// The topics to show (cut lines, banner), or nil.
    func sujets() -> [Analyse.Section]? {
        guard !partage, let s = Analyse.suggestionSeparer(corps), !sujetsEcartes.contains(cleSujets(s)) else { return nil }
        return s
    }

    /// Every topic but the first becomes a note; the first stays here.
    func separerTout(_ s: [Analyse.Section]) {
        sale = true
        enregistrer()
        let texte = corps
        let n = Depot.shared.creerSujets(id, texte, Array(s.dropFirst())).count
        remplacer(Analyse.texteSection(texte, s[0].lignes))
        Depot.shared.annoncer(fe("\(n) nouvelle(s) note(s) créée(s) et classée(s)", "\(n) new note(s) created and filed"))
    }

    /// The scissors of one cut line: that topic alone becomes a note.
    func couper(_ sec: Analyse.Section) {
        sale = true
        enregistrer()
        let texte = corps
        let dossier = Depot.shared.creerSujets(id, texte, [sec]).first ?? ""
        remplacer(Analyse.sansSection(texte, sec.lignes))
        let ou = dossier.isEmpty ? "" : " (\(dossier))"
        Depot.shared.annoncer(fe("« \(sec.titre) » est maintenant une note\(ou)", "“\(sec.titre)” is now a note of its own\(ou)"))
    }

    /// Replaces the whole text (task toggles, conversions) and saves right away.
    func remplacer(_ texte: String) {
        corps = texte
        remplacements += 1
        sale = true
        enregistrer()
    }

    /// An outside change (sync) follows, unless the note is being edited.
    func suivre(_ n: Note) {
        guard !sale else { return }
        if n.body != corps {
            corps = n.body
            remplacements += 1
        }
        if n.title != titre { titre = n.title }
    }
}

// MARK: - the note's bar

struct BarreNote: View {
    let note: Note
    let edition: Edition
    @State private var confirmer: Confirmation?
    @State private var dossier = false
    @State private var photo: PhotosPickerItem?
    @State private var choisirPhoto = false
    @State private var assistant = false

    @ViewBuilder private var choixArchive: some View {
        if note.archivee() {
            Button(t("Restaurer")) { archiver("off") }
        } else {
            Button(fe("Archiver maintenant", "Archive now")) { archiver("at:\(maintenantMs())") }
            Button(fe("Dans 24 h", "In 24 hours")) { archiver("at:\(maintenantMs() + 86_400_000)") }
            Button(fe("Dans 7 jours", "In 7 days")) { archiver("at:\(maintenantMs() + 604_800_000)") }
            if !Analyse.taches(edition.corps).isEmpty && !note.archive.hasPrefix("done") {
                Button(fe("24 h après la dernière case cochée", "24 hours after all tasks are done")) { archiver("done") }
            }
            if note.echeanceArchive != nil || note.archive == "done" {
                Button(fe("Annuler l’archivage", "Cancel schedule")) { archiver("off") }
            }
        }
    }

    private func archiver(_ regle: String) {
        edition.enregistrer()
        Depot.shared.archiver(note.id, regle)
    }

    var body: some View {
        BarreHaut(gauche: AnyView(IconeBouton(icone: Icone.retour, description: t("Retour"), taille: 22) {
            edition.enregistrer()
            Depot.shared.ouverte = nil
        })) {
            Button { dossier = true } label: {
                VStack(alignment: .leading, spacing: 1) {
                    HStack(spacing: 6) {
                        Image(systemName: Icone.dossier).font(P.police(12)).foregroundStyle(P.textePale)
                        Text(note.folder.isEmpty ? t("Aucun dossier") : note.folder).font(P.police(14)).foregroundStyle(P.texte).lineLimit(1)
                    }
                    Text(fe("modifiée ", "edited ") + dateLongue(note.modified)).font(P.police(12)).foregroundStyle(P.textePale).lineLimit(1)
                }
                .padding(.horizontal, 4).padding(.vertical, 2)
            }
            .buttonStyle(.plain)
        } actions: {
            RaccourciAssistant(note: note, edition: edition, ouvert: $assistant)
            if Secrets.detecter(note.body).contains(where: { $0.genre == .motDePasse && note.secretsYes.contains(Secrets.empreinte($0.valeur)) }) {
                IconeBouton(icone: edition.revelerCodes ? Icone.oeilBarre : Icone.oeil,
                            description: t(edition.revelerCodes ? "Cacher les codes" : "Modifier les codes"),
                            teinte: edition.revelerCodes ? P.averti : P.icone, taille: 18) {
                    edition.revelerCodes.toggle()
                }
            }
            if let liste = edition.totalPropose {
                IconeBouton(icone: Icone.somme, description: t("Faire le total des montants"), taille: 18) { edition.ajouterTotal(liste) }
            } else if let suite = edition.pucesProposees {
                IconeBouton(icone: Icone.taches, description: t("En faire une liste de tâches"), taille: 18) {
                    edition.remplacer(Analyse.pucesEnTaches(edition.corps, suite))
                }
            }
            if let sujets = edition.sujets() {
                IconeBouton(icone: Icone.ciseaux, description: t("Séparer"), taille: 18) { edition.separerTout(sujets) }
            }
            if edition.archiveProposee(note) {
                Menu { choixArchive } label: {
                    Image(systemName: "hourglass").font(P.police(18)).foregroundStyle(P.icone).frame(width: 44, height: 44)
                }.accessibilityLabel(fe("Archivage", "Archive settings"))
            }
            Menu {
                Button(fe("Partager", "Share"), systemImage: "square.and.arrow.up") {
                    edition.enregistrer()
                    var copie = note
                    copie.title = edition.titre
                    copie.body = edition.corps
                    Partages.shared.afficher(note: copie)
                }
                Button(fe("À retenir", "Worth remembering"), systemImage: "sparkles") { assistant = true }
                Menu { choixArchive } label: { Label(fe("Archivage", "Archive settings"), systemImage: "hourglass") }
                Button(t("Ajouter une photo"), systemImage: Icone.ajouterImage) { choisirPhoto = true }
                Button(t("Faire le total des montants"), systemImage: Icone.somme) { edition.boutonTotal() }
                Button(t("En faire une liste de tâches"), systemImage: Icone.taches) { edition.boutonListe() }
                Button(t("Séparer en notes (ou la sélection)"), systemImage: Icone.ciseaux) { edition.boutonCiseaux() }
                Divider()
                Button(note.pinned ? fe("Désépingler", "Unpin") : t("Épingler"), systemImage: note.pinned ? Icone.desepingler : Icone.epingle) {
                    edition.enregistrer()
                    if Depot.shared.m.note(note.id) != nil { Depot.shared.epingler(note.id) }
                }
                Button(t("Mettre à la corbeille"), systemImage: Icone.corbeille, role: .destructive) {
                    confirmer = Confirmation(titre: t("Mettre à la corbeille ?"), texte: t("La note va dans la corbeille : on peut la restaurer de là."),
                                             action: t("Corbeille")) {
                        edition.enregistrer()
                        Depot.shared.mettreALaCorbeille(note.id)
                    }
                }
            } label: {
                Image(systemName: "ellipsis").foregroundStyle(P.icone).frame(width: 44, height: 44)
            }
            .accessibilityLabel(fe("Actions de la note", "Note actions"))
        }
        .confirmation($confirmer)
        .sheet(isPresented: $dossier) { DialogueDossier(note: note) }
        .photosPicker(isPresented: $choisirPhoto, selection: $photo, matching: .images)
        .onChange(of: photo) { _, item in
            guard let item else { return }
            photo = nil
            Task {
                guard let octets = try? await item.loadTransferable(type: Data.self) else {
                    Depot.shared.annoncer(t("Image illisible"))
                    return
                }
                edition.enregistrer()
                if let nouveau = Depot.shared.ajouterImage(edition.id, octets, edition.titre, edition.corps) {
                    edition.corps = nouveau
                    edition.sale = false
                    edition.remplacer(nouveau)
                }
            }
        }
    }
}

/// Files the note in a folder ("Travail/Clients"): typed, or picked among the existing ones.
struct DialogueDossier: View {
    let note: Note
    @State private var texte: String
    @Environment(\.dismiss) private var fermer

    init(note: Note) {
        self.note = note
        _texte = State(initialValue: note.folder)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Button(t("Annuler")) { fermer() }.foregroundStyle(P.texte)
                Spacer()
                Text(t("Dossier")).font(P.police(17, weight: .semibold)).foregroundStyle(P.texteFort)
                Spacer()
                Button(t("Classer")) {
                    Depot.shared.changerDossier(note.id, texte)
                    fermer()
                }
                .foregroundStyle(P.accent).fontWeight(.semibold)
            }
            ChampTexte(texte: $texte, indication: t("Aucun dossier (ex. : Travail/Clients)"))
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(Depot.shared.dossiers, id: \.0) { f, _ in
                        Button { texte = f } label: {
                            HStack(spacing: 10) {
                                Image(systemName: Icone.dossier).font(P.police(15)).foregroundStyle(P.icone)
                                Text(f).font(P.police(15)).foregroundStyle(f == texte ? P.texteFort : P.texte)
                                Spacer()
                                if f == texte { Image(systemName: Icone.coche).foregroundStyle(P.accent) }
                            }
                            .padding(.horizontal, 8).padding(.vertical, 10)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(P.menu.ignoresSafeArea())
        .presentationDetents([.medium, .large])
        .presentationBackground(P.menu)
    }
}

// MARK: - the note's page

struct EcranNote: View {
    let note: Note
    let edition: Edition
    @State private var depot = Depot.shared
    @FocusState private var titreActif: Bool

    var body: some View {
        let texte = edition.corps
        let taches = Analyse.taches(texte)
        let enTaches = edition.vueTaches && !taches.isEmpty
        ScrollView {
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .top, spacing: 0) {
                    TextField("", text: Binding(get: { edition.titre }, set: {
                        edition.titre = $0.replacingOccurrences(of: "\n", with: " ")
                        edition.modifie()
                    }), prompt: Text(note.titreAffiche.isEmpty ? t("Titre") : note.titreAffiche).foregroundStyle(P.textePale.opacity(0.6)),
                    axis: .vertical)
                    .font(P.police(26, weight: .bold))
                    .foregroundStyle(P.texteFort)
                    .tint(P.accent)
                    .lineLimit(1...4)
                    .focused($titreActif)
                    .submitLabel(.next)
                    // The split banner comes 20 s after opening (an empty Bannieres never runs a .task).
                    .task(id: edition.id) {
                        try? await Task.sleep(nanoseconds: 20_000_000_000)
                        edition.banniereSujets = true
                    }
                }
                if Partages.shared.partagee(note.id) {
                    Button {
                        edition.enregistrer()
                        Partages.shared.consulter(note.id)
                    } label: {
                        Label(fe("Partagée par moi", "Shared by me"), systemImage: "person.2.fill")
                            .font(P.police(13, weight: .semibold)).foregroundStyle(P.texteFort, P.accent)
                            .padding(.horizontal, 10).padding(.vertical, 7)
                            .background(P.accent.opacity(0.12), in: Forme(r: 8))
                    }
                }
                Bannieres(note: note, edition: edition)
                if !taches.isEmpty {
                    let faites = taches.filter(\.faite).count
                    Segments {
                        Segment(icone: Icone.carnet, libelle: t("Note"), choisi: !enTaches) { edition.vueTaches = false }
                        Segment(icone: Icone.taches, libelle: fe("Tâches ", "Tasks ") + "\(faites)/\(taches.count)", choisi: enTaches) {
                            edition.enregistrer()
                            edition.vueTaches = true
                        }
                    }
                }
                if enTaches {
                    VStack(spacing: 2) {
                        ForEach(taches, id: \.self) { tache in
                            RangeeTache(tache: tache, auBas: { edition.remplacer(Analyse.tacheAuBas(edition.corps, tache.ligne)) }) {
                                edition.remplacer(Analyse.basculer(edition.corps, tache.ligne))
                            }
                        }
                    }
                } else {
                    EditeurNote(edition: edition, secretsOui: note.secretsYes, secretsNon: note.secretsNo, taille: edition.taille, revelerCodes: edition.revelerCodes)
                    let images = depot.images[note.id] ?? []
                    ForEach(images) { i in
                        Vignette(info: i, ajuster: true)
                            .frame(maxWidth: .infinity)
                            .frame(maxHeight: 420)
                            .clipShape(Forme(r: 10))
                    }
                }
                Spacer().frame(height: 160)
            }
            .padding([.horizontal, .top], 18)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(P.fil)
        .onChange(of: note) { _, n in edition.suivre(n) }
        .onDisappear { edition.enregistrer() }
    }
}

/// A task row (the desktop's `task_row`): checkbox (or a row that slides), text that wraps under
/// its first line, due chip, all at the settings' text size.
struct RangeeTache: View {
    let tache: Analyse.Tache
    let auBas: () -> Void
    let action: () -> Void

    var body: some View {
        TacheGlissante(faite: tache.faite, basculer: action, auBas: auBas) { rangee }
    }

    var rangee: some View {
        let k = TailleTexte.shared.echelle
        let due = tache.faite ? nil : Echeances.dansTexte(tache.texte, Jour.aujourdhui)
        return Button(action: action) {
            HStack(alignment: .top, spacing: 10 * k) {
                MarqueTache(faite: tache.faite, taille: 18 * k).padding(.top, 1)
                VStack(alignment: .leading, spacing: 4) {
                    Text(tache.texte).font(P.police(15 * k)).foregroundStyle(tache.faite ? P.textePale : P.texteFort)
                        .strikethrough(tache.faite).lineSpacing(3).multilineTextAlignment(.leading)
                    if let due { PuceEcheance(due: due, taille: 13 * k) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 8).padding(.vertical, 7)
            .contentShape(Rectangle())
        }
        .buttonStyle(RangeeStyle())
    }
}

/// The smart banners (the desktop's `render_banners`): password question, bullets → tasks.
struct Bannieres: View {
    let note: Note
    let edition: Edition
    @State private var depot = Depot.shared

    var body: some View {
        EtatArchive(note: note, edition: edition)
        let texte = edition.corps
        let question = Secrets.detecter(texte).first {
            let e = Secrets.empreinte($0.valeur)
            return $0.genre == .motDePasse && !note.secretsYes.contains(e) && !note.secretsNo.contains(e)
        }
        if let q = question {
            let montre = String(q.valeur.unicodeScalars.prefix(3)) + "•••"
            Bandeau(couleur: P.averti) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(fe("« \(montre) » ressemble à un mot de passe. Est-ce un mot de passe?", "“\(montre)” looks like a password. Is it one?"))
                        .font(P.police(14)).foregroundStyle(P.texte)
                    HStack(spacing: 8) {
                        Bouton(libelle: t("Oui, le cacher"), primaire: true) {
                            edition.sale = true
                            edition.enregistrer()
                            Depot.shared.repondreSecret(note.id, q.valeur, true)
                        }
                        Bouton(libelle: t("Non")) {
                            edition.sale = true
                            edition.enregistrer()
                            Depot.shared.repondreSecret(note.id, q.valeur, false)
                        }
                    }
                }
            }
        }
        if edition.banniereSujets, let sujets = edition.sujets() {
            let noms = sujets.map { s in s.tags.first.map { "#\($0)" } ?? fe("« \(s.titre) »", "“\(s.titre)”") }.joined(separator: ", ")
            Bandeau(couleur: P.tag) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(fe("Cette note touche \(sujets.count) sujets (\(noms)). Séparer et reclasser?",
                            "This note covers \(sujets.count) topics (\(noms)). Split and refile?"))
                        .font(P.police(14)).foregroundStyle(P.texte)
                    HStack(spacing: 8) {
                        Bouton(libelle: t("Séparer"), primaire: true) { edition.separerTout(sujets) }
                        Bouton(libelle: t("Plus tard")) { edition.sujetsEcartes.insert(edition.cleSujets(sujets)) }
                    }
                }
            }
        }
        // Amounts on several lines: a total under them? (One question at a time.)
        let _ = depot.version
        let liste = edition.totalPropose
        if let liste {
            let somme = Totaux.apercu(texte, liste, Langue.anglais)
            Bandeau(couleur: P.accent) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(fe("Plusieurs montants détectés. Ajouter le total en bas : \(somme)?", "Several amounts found. Add the total below: \(somme)?"))
                        .font(P.police(14)).foregroundStyle(P.texte)
                    HStack(spacing: 8) {
                        Bouton(libelle: t("Ajouter le total"), primaire: true) { edition.ajouterTotal(liste) }
                        Bouton(libelle: t("Non merci")) { depot.refuserTotal(note.id) }
                    }
                }
            }
        } else if let suite = edition.pucesProposees {
            Bandeau(couleur: P.succes) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(fe("\(suite.count) points détectés. En faire des tâches?", "\(suite.count) bullet points found. Make them tasks?"))
                        .font(P.police(14)).foregroundStyle(P.texte)
                    HStack(spacing: 8) {
                        Bouton(libelle: t("Transformer"), primaire: true) {
                            edition.remplacer(Analyse.pucesEnTaches(edition.corps, suite))
                            Depot.shared.annoncer(t("Transformé en tâches"))
                        }
                        Bouton(libelle: t("Non merci")) { edition.pucesEcartees.insert(suite.lowerBound) }
                    }
                }
            }
        }
    }
}

// MARK: - pictures

private let cacheImages = NSCache<NSString, UIImage>()

/// A note's picture (its scribbles burnt in), loaded off the main thread at about `cote` px.
struct Vignette: View {
    let info: ImageInfo
    var ajuster = false
    var cote: CGFloat = 1080
    @State private var image: UIImage?

    var body: some View {
        let cle = "\(info.id)@\(info.modified)@\(Int(cote))" as NSString
        Group {
            if let img = image ?? cacheImages.object(forKey: cle) {
                if ajuster {
                    Image(uiImage: img).resizable().aspectRatio(contentMode: .fit)
                } else {
                    Color.clear.overlay(Image(uiImage: img).resizable().aspectRatio(contentMode: .fill)).clipped()
                }
            } else {
                P.surface.aspectRatio(ajuster ? 4 / 3 : nil, contentMode: .fit)
            }
        }
        .task(id: cle) {
            if cacheImages.object(forKey: cle) != nil { return }
            let m = Depot.shared.m!
            let c = cote
            let img = await Task.detached(priority: .userInitiated) { () -> UIImage? in
                let fm = FileManager.default
                let url = fm.fileExists(atPath: m.cheminImage(info.id).path) ? m.cheminImage(info.id) : m.cheminOriginal(info.id)
                guard let src = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
                let opts: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: c,
                                             kCGImageSourceCreateThumbnailWithTransform: true]
                return CGImageSourceCreateThumbnailAtIndex(src, 0, opts as CFDictionary).map { UIImage(cgImage: $0) }
            }.value
            if let img {
                cacheImages.setObject(img, forKey: cle)
                image = img
            }
        }
    }
}

private struct EtatArchive: View {
    let note: Note
    let edition: Edition

    private func archiver(_ regle: String) {
        edition.enregistrer()
        Depot.shared.archiver(note.id, regle)
    }

    private var statut: String? {
        if note.archivee() { return fe("Note archivée", "Archived note") }
        if let date = note.echeanceArchive { return fe("Archivage prévu le ", "Scheduled for ") + dateLongue(date) }
        if note.archive == "done" { return fe("Archivage 24 h après la dernière case cochée", "Archive 24 hours after all tasks are done") }
        if edition.archiveProposee(note) {
            return fe("Liste ponctuelle? Archiver 24 h après la dernière case cochée?", "One-time list? Archive 24 hours after all tasks are done?")
        }
        return nil
    }

    var body: some View {
        if let statut {
            Bandeau(couleur: P.accent) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(statut).font(P.police(14)).foregroundStyle(P.texte)
                    if note.archive.isEmpty {
                        HStack {
                            Bouton(libelle: fe("Oui", "Yes"), primaire: true) { archiver("done") }
                            Bouton(libelle: fe("Non merci", "No thanks")) { archiver("off") }
                        }
                    } else {
                        Bouton(libelle: note.archivee() ? t("Restaurer") : fe("Annuler l’archivage", "Cancel schedule")) { archiver("off") }
                    }
                }
            }
        }
    }
}
