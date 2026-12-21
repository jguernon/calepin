import SwiftUI

/// The phone layout (Android's ui/App.kt, the desktop's `compact`): one
/// column, the rail in a drawer, the score bar at the bottom.
struct AppView: View {
    @State private var depot = Depot.shared
    @State private var edition: Edition?
    @State private var vider: Confirmation?
    @State private var partages = Partages.shared

    var body: some View {
        let note = depot.vue == .notes ? depot.note(depot.ouverte) : nil
        ZStack(alignment: .bottomTrailing) {
            VStack(spacing: 0) {
                if let note, let e = edition, e.id == note.id {
                    BarreNote(note: note, edition: e).id(note.id)
                } else {
                    barrePrincipale
                }
                ZStack {
                    P.fil
                    if let note, let e = edition, e.id == note.id {
                        // The note stops above the bar (its text scrolls on its own).
                        EcranNote(note: note, edition: e).id(note.id).padding(.bottom, BarreScore.hauteur)
                    } else {
                        switch depot.vue {
                        case .notes: EcranListe()
                        case .taches: EcranTaches()
                        case .boucles: EcranBoucles()
                        case .photos: EcranPhotos()
                        case .corbeille: EcranCorbeille()
                        case .reglages: EcranReglages()
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                // Like Jasette's bottom bar: a full-width panel floating over
                // the content, which scrolls underneath, blurred.
                .overlay(alignment: .bottom) { BarreScore() }
            }
            if edition == nil && depot.vue != .reglages && depot.vue != .corbeille {
                BoutonNouveau { depot.nouvelle() }
                    .padding(.trailing, 16)
                    .padding(.bottom, BarreScore.hauteur + 16)
            }
            Tiroir()
        }
        .background(P.fond.ignoresSafeArea())
        .task(id: depot.version) {
            guard let prochaine = depot.notes.compactMap(\.echeanceArchive).min() else { return }
            while !Task.isCancelled {
                let reste = prochaine - maintenantMs()
                if reste <= 0 { depot.recharger(); return }
                try? await Task.sleep(nanoseconds: UInt64(min(reste, 30_000)) * 1_000_000)
            }
        }
        .confirmation($vider)
        .sheet(isPresented: $depot.noteRapideOuverte) { NoteRapide() }
        .sheet(item: $partages.destination) { cible in EcranPartage(cible: cible).id(cible.id) }
        .onChange(of: depot.ouverte, initial: true) { _, id in suivreOuverte(id) }
        .onChange(of: depot.vue) { _, _ in suivreOuverte(depot.ouverte) }
        .onChange(of: depot.version) { _, _ in
            // The open note went away (trash, sync): back to the list.
            if let id = depot.ouverte, depot.vue == .notes, depot.note(id) == nil { depot.ouverte = nil }
        }
    }

    private func suivreOuverte(_ id: String?) {
        if let id, depot.vue == .notes, let n = depot.note(id) {
            if edition?.id != id {
                edition?.enregistrer()
                edition = Edition(n)
            }
        } else {
            edition?.enregistrer()
            edition = nil
        }
    }

    private var titre: String {
        switch depot.vue {
        case .taches: return t("Tâches")
        case .boucles: return t("Boucles ouvertes")
        case .photos: return t("Photos")
        case .corbeille: return t("Corbeille")
        case .reglages: return t("Réglages")
        case .notes:
            switch depot.filtre {
            case .archive: return "Archive"
            case .toutes: return "Calepin"
            case .tag(let n): return "#\(n)"
            case .dossier(let c): return c
            }
        }
    }

    private var barrePrincipale: some View {
        BarreHaut(gauche: AnyView(IconeBouton(icone: Icone.menu, description: t("Menu"), taille: 20) {
            withAnimation(.easeOut(duration: 0.22)) { depot.tiroir = true }
        })) {
            Text(titre).font(P.police(22, weight: .bold)).foregroundStyle(P.texteFort).lineLimit(1)
        } actions: {
            if depot.vue == .corbeille && !depot.corbeille.isEmpty {
                Button(t("Vider la corbeille")) {
                    let n = depot.corbeille.count
                    vider = Confirmation(titre: t("Vider la corbeille ?"),
                                         texte: fe("Supprimer \(n) note(s) pour toujours ?", "Delete \(n) note(s) forever?"),
                                         action: t("Vider")) { depot.viderCorbeille() }
                }
                .font(P.police(15)).foregroundStyle(P.danger).padding(.trailing, 10)
            } else if depot.vue == .notes && depot.filtre != .toutes {
                IconeBouton(icone: Icone.fermer, description: t("Toutes les notes"), taille: 17) { depot.filtre = .toutes }
            }
        }
    }
}

// MARK: - score bar

/// The desktop's bottom bar: words (rolling, « +N » on a gain), tasks, toast, sync.
struct BarreScore: View {
    static let hauteur: CGFloat = 68
    @State private var depot = Depot.shared
    @State private var gain: Int?
    @State private var avant = 0
    @State private var etat = ""

    var body: some View {
        let notes = depot.notes
        let mots = notes.reduce(0) { $0 + Analyse.mots($1.title) + Analyse.mots($1.body) }
        let taches = notes.flatMap { Analyse.taches($0.body) }
        let faites = taches.filter(\.faite).count
        let morceaux = etat.components(separatedBy: " · ")
        HStack(alignment: .center, spacing: 6) {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 6) {
                    Image(systemName: Icone.crayon).font(P.police(13)).foregroundStyle(P.accent)
                    Text(entier(mots)).font(P.police(14, weight: .bold)).foregroundStyle(P.texteFort)
                        .contentTransition(.numericText(value: Double(mots)))
                        .animation(.easeOut(duration: 0.6), value: mots)
                    Text(t("mots")).font(P.police(14)).foregroundStyle(P.textePale)
                    if let g = gain {
                        Text("+\(g)").font(P.police(14, weight: .bold)).foregroundStyle(P.succes)
                            .transition(.opacity)
                    }
                }
                HStack(spacing: 6) {
                    Image(systemName: Icone.caseCochee).font(P.police(13)).foregroundStyle(P.succes)
                    Text("\(entier(faites))/\(entier(taches.count))").font(P.police(14, weight: .bold)).foregroundStyle(P.texteFort)
                    Text(t("tâches")).font(P.police(14)).foregroundStyle(P.textePale)
                }
            }
            Spacer(minLength: 4)
            if let toast = depot.toast {
                Text(toast).font(P.police(13)).foregroundStyle(P.texteFort).lineLimit(1)
                    .padding(.horizontal, 10).padding(.vertical, 2)
                    .background(P.choisi, in: Forme(r: 6))
            } else if !etat.isEmpty {
                VStack(alignment: .trailing, spacing: 6) {
                    HStack(spacing: 5) {
                        Image(systemName: Icone.synchro).font(P.police(11)).foregroundStyle(P.textePale)
                        Text(morceaux[0]).font(P.police(13)).foregroundStyle(P.textePale).lineLimit(1)
                    }
                    if morceaux.count > 1 {
                        Text(morceaux[1] + " " + t("appareil(s)")).font(P.police(13)).foregroundStyle(P.textePale).lineLimit(1)
                    }
                }
            }
        }
        .padding(.horizontal, 18)
        .frame(height: Self.hauteur)
        .frame(maxWidth: .infinity)
        .background {
            ZStack {
                Givre()
                P.barre.opacity(0.62)
            }
            .ignoresSafeArea(edges: .bottom)
        }
        .overlay(alignment: .top) { Rectangle().fill(P.traitFin).frame(height: 1) }
        .onChange(of: mots) { ancien, nouveau in
            if nouveau > ancien && ancien > 0 {
                withAnimation(.easeOut(duration: 0.2)) { gain = nouveau - ancien }
                Task {
                    try? await Task.sleep(nanoseconds: 1_800_000_000)
                    withAnimation(.easeOut(duration: 0.4)) { gain = nil }
                }
            }
        }
        .task(id: depot.toastNo) {
            guard depot.toast != nil else { return }
            try? await Task.sleep(nanoseconds: 2_600_000_000)
            if !Task.isCancelled { depot.toast = nil }
        }
        .task {
            while !Task.isCancelled {
                etat = etatSynchro()
                try? await Task.sleep(nanoseconds: 1_000_000_000)
            }
        }
    }
}

/// The sync line (the desktop's `sync_status`), short for a phone.
@MainActor
func etatSynchro() -> String {
    guard let m = Depot.shared.m, Synchro.coffre(m) != nil else { return "" }
    let p = Synchroniseur.shared.etat.split(separator: " ", maxSplits: 3).map(String.init)
    switch p.first {
    case "ok": return "\(t("Synchro")) \(p.count > 3 ? p[3] : "") · \(p.count > 1 ? p[1] : "0")/\(p.count > 2 ? p[2] : "0")"
    case "err": return t("Synchro : erreur")
    default: return t("Cherche…")
    }
}

// MARK: - drawer

/// The rail in a drawer (the desktop's phone layout), on frosted glass.
struct Tiroir: View {
    @State private var depot = Depot.shared

    var body: some View {
        ZStack(alignment: .leading) {
            if depot.tiroir {
                Color.black.opacity(0.3).ignoresSafeArea()
                    .onTapGesture { fermer() }
                    .transition(.opacity)
                contenu
                    .frame(width: 300)
                    .frame(maxHeight: .infinity)
                    // The panel runs under the status bar, its content stays below it.
                    .background {
                        ZStack(alignment: .trailing) {
                            Givre()
                            P.menu.opacity(0.72)
                            Rectangle().fill(P.traitFin).frame(width: 1)
                        }
                        .ignoresSafeArea(edges: .vertical)
                    }
                    .transition(.move(edge: .leading))
                    .gesture(DragGesture().onEnded { if $0.translation.width < -60 { fermer() } })
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .allowsHitTesting(depot.tiroir)
    }

    private func fermer() { withAnimation(.easeIn(duration: 0.18)) { depot.tiroir = false } }

    private func aller(_ v: Vue, _ f: Filtre? = nil) {
        depot.vue = v
        if let f {
            depot.filtre = f
            depot.onglet = .notes
        }
        depot.ouverte = nil
        fermer()
    }

    private var contenu: some View {
        let v = depot.vue
        let ouvertes = depot.notes.reduce(0) { $0 + Analyse.taches($1.body).filter { !$0.faite }.count }
        let ids = Set(depot.notes.map(\.id))
        let nbPhotos = depot.images.filter { ids.contains($0.key) }.values.reduce(0) { $0 + $1.count }
        return VStack(alignment: .leading, spacing: 0) {
            Text("Calepin").font(P.police(21, weight: .bold)).foregroundStyle(P.texteFort)
                .padding(.leading, 10).padding(.top, 16).padding(.bottom, 12)
            ElementTiroir(icone: Icone.carnet, libelle: t("Toutes les notes"), compte: depot.notes.count, actif: v == .notes && depot.filtre == .toutes) {
                aller(.notes, .toutes)
            }
            ElementTiroir(icone: Icone.taches, libelle: t("Tâches"), compte: ouvertes, actif: v == .taches) { aller(.taches) }
            ElementTiroir(icone: Icone.boucles, libelle: t("Boucles ouvertes"), compte: Boucles.recentes(depot.notes).count, actif: v == .boucles) { aller(.boucles) }
            ElementTiroir(icone: Icone.photos, libelle: t("Photos"), compte: nbPhotos, actif: v == .photos) { aller(.photos) }
            ElementTiroir(icone: "person.2", libelle: fe("Notes partagées", "Shared notes"), compte: Partages.shared.nombre, actif: false) {
                depot.tiroir = false
                Partages.shared.afficher()
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if !depot.dossiers.isEmpty {
                        TitreSection(texte: t("Dossiers"))
                        ForEach(depot.dossiers, id: \.0) { f, n in
                            let profondeur = f.filter { $0 == "/" }.count
                            ElementTiroir(icone: Icone.dossier, libelle: String(f.split(separator: "/").last ?? ""), compte: n,
                                          actif: v == .notes && depot.filtre == .dossier(f), retrait: CGFloat(profondeur * 14)) {
                                aller(.notes, .dossier(f))
                            }
                        }
                    }
                    if !depot.hashtags.isEmpty {
                        TitreSection(texte: "Hashtags")
                        ForEach(depot.hashtags.prefix(60), id: \.0) { tag, n in
                            ElementTiroir(icone: Icone.diese, libelle: tag, compte: n, actif: v == .notes && depot.filtre == .tag(tag)) {
                                aller(.notes, .tag(tag))
                            }
                        }
                    }
                }
                .padding(.top, 8)
            }
            .scrollIndicators(.hidden)
            Rectangle().fill(P.traitFin).frame(height: 1).padding(.vertical, 4)
            ElementTiroir(icone: "archivebox", libelle: "Archive", compte: depot.archives.count,
                          actif: v == .notes && depot.filtre == .archive) { aller(.notes, .archive) }
            ElementTiroir(icone: Icone.corbeille, libelle: fe("Notes supprimées", "Deleted notes"), compte: depot.corbeille.isEmpty ? nil : depot.corbeille.count,
                          actif: v == .corbeille) { aller(.corbeille) }
            ElementTiroir(icone: Icone.reglages, libelle: t("Réglages"), compte: nil, actif: v == .reglages) { aller(.reglages) }
        }
        .padding(.horizontal, 10)
        .safeAreaPadding(.vertical)
        .padding(.bottom, 8)
    }
}

/// A row of the rail (the desktop's `nav_item`).
struct ElementTiroir: View {
    let icone: String
    let libelle: String
    let compte: Int?
    let actif: Bool
    var retrait: CGFloat = 0
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: icone).font(P.police(17)).foregroundStyle(actif ? P.texteFort : P.icone).frame(width: 22)
                Text(libelle).font(P.police(15)).foregroundStyle(actif ? P.texteFort : P.texte).lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let compte { Text("\(compte)").font(P.police(13)).foregroundStyle(P.textePale) }
            }
            .padding(.leading, 10 + retrait).padding(.trailing, 10).padding(.vertical, 10)
            .background(actif ? P.choisi.opacity(0.85) : .clear, in: Forme(r: 10))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
