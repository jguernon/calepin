import SwiftUI

/// The list column (the desktop's `render_list`): Notes | Échéances, header, search, rows.
struct EcranListe: View {
    @State private var depot = Depot.shared

    var body: some View {
        let auj = Jour.aujourdhui
        let elements = elementsEcheances(depot.notes, auj)
        let urgents = elements.filter { e in !e.faite && (e.due.flatMap { Echeances.lire($0)?.0 }.map { $0 <= auj } ?? false) }.count
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 10) {
                Segments {
                    Segment(icone: Icone.carnet, libelle: t("Notes"), choisi: depot.onglet == .notes) { depot.onglet = .notes }
                    Segment(icone: Icone.calendrier, libelle: t("Échéances"), choisi: depot.onglet == .echeances, badge: urgents) {
                        depot.onglet = .echeances
                    }
                }
                if depot.onglet == .notes {
                    HStack {
                        Text(entete).font(P.police(18, weight: .bold)).foregroundStyle(P.texteFort).lineLimit(1).padding(.leading, 12)
                        Spacer()
                        // The clock: the list as the timeline (blue while on).
                        IconeBouton(icone: Icone.horloge, description: t("Ligne du temps"), teinte: depot.horloge ? P.accent : P.icone) {
                            withAnimation(.easeOut(duration: 0.28)) { depot.horloge.toggle() }
                        }
                        .background(Circle().fill(depot.horloge ? P.accent.opacity(0.18) : .clear))
                    }
                    ChampFiltre(texte: $depot.recherche)
                }
            }
            .padding(.horizontal, 14).padding(.top, 14).padding(.bottom, 10)
            if depot.onglet == .echeances {
                ListeEcheances(elements: elements)
            } else {
                if depot.horloge {
                    EcranLigneDuTemps(montrees: filtrees())
                        .transition(.asymmetric(insertion: .move(edge: .leading).combined(with: .opacity), removal: .opacity))
                } else {
                    ListeNotes(notes: filtrees()).transition(.opacity)
                }
            }
        }
        // The page's black: each note stands out as its own card.
        .background(P.fil)
    }

    private var entete: String {
        switch depot.filtre {
        case .archive: return "Archive"
        case .toutes: return t("Toutes les notes")
        case .tag(let n): return "#\(n)"
        case .dossier(let c): return c
        }
    }

    private func filtrees() -> [Note] {
        let q = depot.recherche.trimmingCharacters(in: .whitespaces).lowercased()
        return (depot.filtre == .archive ? depot.archives : depot.notes).filter { n in
            switch depot.filtre {
            case .toutes, .archive: return true
            case .tag(let t): return Analyse.hashtags("\(n.title)\n\(n.body)").contains(t)
            case .dossier(let c): return n.folder == c || n.folder.hasPrefix(c + "/")
            }
        }.filter { q.isEmpty || $0.title.lowercased().contains(q) || $0.body.lowercased().contains(q) }
    }
}

struct ListeNotes: View {
    let notes: [Note]

    var body: some View {
        ScrollView {
            LazyVStack(spacing: 0) {
                if notes.isEmpty {
                    Text(t("Aucune note")).font(P.police(14)).foregroundStyle(P.textePale).padding(32)
                }
                ForEach(notes) { RangeeNote(n: $0) }
                Spacer().frame(height: 150)
            }
        }
        .scrollDismissesKeyboard(.immediately)
    }
}

/// A row of the list: a note on the page's black as its own card.
struct RangeeNote: View {
    let n: Note

    var body: some View {
        CarteNote(n: n).padding(.horizontal, 14).padding(.bottom, 6)
    }
}

/// A note as a card, read at a glance (the desktop's `note_row`): title and date,
/// the first line of text, the pictures as small thumbnails, then the tasks as a
/// « Tâches 2/4 » pill with its bar, and the folder. `petite`: the timeline's,
/// a little smaller, with the hour (the day is above it).
struct CarteNote: View {
    let n: Note
    var petite = false
    var partage: String? = nil
    var dateVisible = true
    var ouvrir: (() -> Void)? = nil
    @State private var depot = Depot.shared

    var body: some View {
        let corps = Partages.shared.apercu(n.id) ?? n.body
        let apercu = Secrets.masquer(Analyse.apercuLigne(n.titreAffiche, corps), n.secretsYes)
        let taches = Analyse.taches(corps)
        let faites = taches.filter(\.faite).count
        let photos = (depot.images[n.id] ?? []).filter { !$0.deleted }
        let cote: CGFloat = petite ? 34 : 40
        Button {
            if let ouvrir { ouvrir() }
            else if Partages.shared.partagee(n.id) { Partages.shared.consulter(n.id) }
            else { depot.ouvrir(n.id) }
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    if partage != nil || Partages.shared.partagee(n.id) {
                        Image(systemName: "person.2.fill").font(P.police(13)).foregroundStyle(P.accent)
                            .accessibilityLabel(fe("Note partagée", "Shared note"))
                    }
                    if n.pinned {
                        Image(systemName: Icone.epingle).font(P.police(11)).foregroundStyle(P.averti)
                    }
                    Text(n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche)
                        .font(P.police(petite ? 15 : 16, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if dateVisible {
                        Text(petite ? heure(n.modified) : dateCourte(n.modified)).font(P.police(12)).foregroundStyle(P.textePale)
                    }
                }
                if let partage { Text(partage).font(P.police(12)).foregroundStyle(P.textePale).lineLimit(1) }
                if !apercu.isEmpty {
                    Text(apercu).font(P.police(petite ? 13 : 14)).foregroundStyle(P.apercu).lineLimit(1)
                }
                if !photos.isEmpty {
                    HStack(spacing: 5) {
                        ForEach(Array(photos.prefix(4))) { i in
                            Vignette(info: i, cote: 160).frame(width: cote, height: cote).clipShape(Forme(r: 6))
                        }
                        if photos.count > 4 {
                            Text("+\(photos.count - 4)").font(P.police(12, weight: .semibold)).foregroundStyle(P.texte)
                                .frame(width: cote, height: cote).background(P.surface, in: Forme(r: 6))
                        }
                    }
                    .padding(.top, 2)
                }
                if !taches.isEmpty || !n.folder.isEmpty {
                    HStack(spacing: 10) {
                        if !taches.isEmpty {
                            // Blue while some remain, green once all are done.
                            let teinte = faites == taches.count ? P.succes : P.accent
                            HStack(spacing: 5) {
                                Image(systemName: Icone.caseCochee).font(P.police(10))
                                Text("\(t("Tâches")) \(faites)/\(taches.count)").font(P.police(12, weight: .semibold))
                                ZStack(alignment: .leading) {
                                    Capsule().fill(teinte.opacity(0.25))
                                    Capsule().fill(teinte).frame(width: 36 * CGFloat(faites) / CGFloat(taches.count))
                                }
                                .frame(width: 36, height: 4)
                                .padding(.leading, 2)
                            }
                            .foregroundStyle(teinte)
                            .padding(.horizontal, 8).padding(.vertical, 3)
                            .background(teinte.opacity(0.14), in: Capsule())
                        }
                        if !n.folder.isEmpty {
                            HStack(spacing: 4) {
                                Image(systemName: Icone.dossier).font(P.police(10))
                                Text(n.folder).font(P.police(12)).lineLimit(1)
                            }
                            .foregroundStyle(P.textePale)
                        }
                    }
                    .padding(.top, 2)
                }
            }
            .padding(.horizontal, petite ? 10 : 12).padding(.vertical, petite ? 8 : 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(P.liste, in: Forme(r: 10))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// A row's press highlight (Android's ripple, softer).
struct RangeeStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? P.choisi.opacity(0.6) : .clear, in: Forme(r: 10))
    }
}

// MARK: - due

/// A task with its due date (the desktop's `DueItem`).
struct ElementEcheance: Identifiable {
    let noteId: String
    let titreNote: String
    let texte: String
    let due: String?
    let faite: Bool
    let ligne: Int
    var id: String { "\(noteId)-\(ligne)" }
}

/// Every task of every note, earliest due first, undated last (the desktop's `due_items`).
func elementsEcheances(_ notes: [Note], _ auj: Jour) -> [ElementEcheance] {
    let l = notes.flatMap { n in
        Analyse.taches(n.body).map {
            ElementEcheance(noteId: n.id, titreNote: n.titreAffiche, texte: $0.texte, due: Echeances.dansTexte($0.texte, auj), faite: $0.faite, ligne: $0.ligne)
        }
    }
    // Stable sort, as Kotlin's sortedWith.
    return l.enumerated().sorted { a, b in
        switch (a.element.due, b.element.due) {
        case let (x?, y?): return x != y ? x < y : a.offset < b.offset
        case (.some, nil): return true
        case (nil, .some): return false
        default: return a.offset < b.offset
        }
    }.map(\.element)
}

struct ListeEcheances: View {
    let elements: [ElementEcheance]

    var body: some View {
        let auj = Jour.aujourdhui
        let finSemaine = auj.plus(7)
        let titres: [(String, Color)] = [
            (t("En retard"), P.danger), (t("Aujourd'hui"), P.averti), (t("Demain"), P.accent), (t("Cette semaine"), P.accent),
            (t("Plus tard"), P.textePale), (t("Sans date"), P.textePale), (t("Fait"), P.succes),
        ]
        var groupes = Array(repeating: [ElementEcheance](), count: 7)
        for e in elements {
            let g: Int
            if e.faite {
                g = 6
            } else if let due = e.due, let (d, _) = Echeances.lire(due) {
                if Echeances.enRetard(due) { g = 0 } else if d == auj { g = 1 } else if d == auj.plus(1) { g = 2 } else if d <= finSemaine { g = 3 } else { g = 4 }
            } else {
                g = 5
            }
            groupes[g].append(e)
        }
        return ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if elements.isEmpty {
                    Text(t("Rien d'échu. Les tâches - [ ] avec une date (« demain », « vendredi 17 h », « 15 déc ») apparaissent ici."))
                        .font(P.police(14)).foregroundStyle(P.textePale).padding(16)
                }
                ForEach(0..<7, id: \.self) { g in
                    if !groupes[g].isEmpty {
                        HStack(spacing: 6) {
                            Text(titres[g].0.uppercased()).foregroundStyle(titres[g].1)
                            Text("\(groupes[g].count)").foregroundStyle(P.textePale)
                        }
                        .font(P.police(12, weight: .bold))
                        .padding(.leading, 8).padding(.top, 14).padding(.bottom, 4)
                        ForEach(groupes[g].prefix(g == 6 ? 30 : 500)) { RangeeEcheance(e: $0) }
                    }
                }
                Spacer().frame(height: 150)
            }
            .padding(.horizontal, 14)
        }
    }
}

struct RangeeEcheance: View {
    let e: ElementEcheance

    var body: some View {
        TacheGlissante(faite: e.faite, basculer: { Depot.shared.basculerTache(e.noteId, e.ligne) }, auBas: nil,
                       toucher: { Depot.shared.ouvrir(e.noteId) }) { rangee }
    }

    private var rangee: some View {
        let k = TailleTexte.shared.echelle
        return HStack(alignment: .top, spacing: 8) {
            Button { Depot.shared.basculerTache(e.noteId, e.ligne) } label: {
                MarqueTache(faite: e.faite, taille: 18 * k).frame(width: 28 * k, height: 28 * k)
            }
            .buttonStyle(.plain)
            VStack(alignment: .leading, spacing: 4) {
                Text(e.texte).font(P.police(15 * k)).foregroundStyle(e.faite ? P.textePale : P.texteFort)
                    .strikethrough(e.faite)
                    .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 8) {
                    if let d = e.due { PuceEcheance(due: d, taille: 13 * k) }
                    Text(e.titreNote).font(P.police(12 * k)).foregroundStyle(P.textePale).lineLimit(1)
                }
            }
            .padding(.top, 4 * k)
        }
        .padding(.horizontal, 8).padding(.vertical, 7)
        .contentShape(Rectangle())
        .onTapGesture { Depot.shared.ouvrir(e.noteId) }
    }
}
