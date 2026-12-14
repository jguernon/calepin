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
        .background(P.liste)
    }

    private var entete: String {
        switch depot.filtre {
        case .toutes: return t("Toutes les notes")
        case .tag(let n): return "#\(n)"
        case .dossier(let c): return c
        }
    }

    private func filtrees() -> [Note] {
        let q = depot.recherche.trimmingCharacters(in: .whitespaces).lowercased()
        return depot.notes.filter { n in
            switch depot.filtre {
            case .toutes: return true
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

/// A row of the list: title, date, a one-line preview (passwords masked), folder and tasks.
struct RangeeNote: View {
    let n: Note

    var body: some View {
        let mots = n.body.split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
        let apercu = Secrets.masquer(String(mots.prefix(120)), n.secretsYes)
        let taches = Analyse.taches(n.body)
        Button { Depot.shared.ouvrir(n.id) } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    if n.pinned {
                        Image(systemName: Icone.epingle).font(P.police(11)).foregroundStyle(P.averti)
                    }
                    Text(n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche)
                        .font(P.police(16, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Text(dateCourte(n.modified)).font(P.police(12)).foregroundStyle(P.textePale)
                }
                if !apercu.isEmpty {
                    Text(apercu).font(P.police(14)).foregroundStyle(P.apercu).lineLimit(1)
                }
                if !taches.isEmpty || !n.folder.isEmpty {
                    HStack(spacing: 10) {
                        if !n.folder.isEmpty {
                            HStack(spacing: 4) {
                                Image(systemName: Icone.dossier).font(P.police(10))
                                Text(n.folder).font(P.police(12)).lineLimit(1)
                            }
                        }
                        if !taches.isEmpty {
                            HStack(spacing: 4) {
                                Image(systemName: Icone.caseCochee).font(P.police(10))
                                Text("\(taches.filter(\.faite).count)/\(taches.count)").font(P.police(12))
                            }
                        }
                    }
                    .foregroundStyle(P.textePale)
                }
            }
            .padding(.horizontal, 12).padding(.vertical, 10)
            .contentShape(Rectangle())
        }
        .buttonStyle(RangeeStyle())
        .padding(.horizontal, 14)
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
        HStack(alignment: .top, spacing: 8) {
            Button { Depot.shared.basculerTache(e.noteId, e.ligne) } label: {
                Image(systemName: e.faite ? Icone.caseCochee : Icone.caseVide).font(P.police(18))
                    .foregroundStyle(e.faite ? P.succes : P.icone).frame(width: 28, height: 28)
            }
            .buttonStyle(.plain)
            VStack(alignment: .leading, spacing: 4) {
                Text(e.texte).font(P.police(15)).foregroundStyle(e.faite ? P.textePale : P.texteFort)
                    .strikethrough(e.faite)
                    .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 8) {
                    if let d = e.due { PuceEcheance(due: d) }
                    Text(e.titreNote).font(P.police(12)).foregroundStyle(P.textePale).lineLimit(1)
                }
            }
            .padding(.top, 4)
        }
        .padding(.horizontal, 8).padding(.vertical, 7)
        .contentShape(Rectangle())
        .onTapGesture { Depot.shared.ouvrir(e.noteId) }
    }
}
