import SwiftUI

// MARK: - tasks

/// Every task grouped by note, with À faire / Faites / Toutes (the desktop's `render_tasks`).
struct EcranTaches: View {
    @State private var depot = Depot.shared
    @State private var nouvelle = ""

    var body: some View {
        let f = depot.filtreTaches
        let filtres: [(FiltreTaches, String)] = [(.aFaire, t("À faire")), (.faites, t("Faites")), (.toutes, t("Toutes"))]
        let toutes = depot.notes.flatMap { Analyse.taches($0.body) }
        let pct = toutes.isEmpty ? 0 : CGFloat(toutes.filter(\.faite).count) / CGFloat(toutes.count)
        let groupes: [(Note, [Analyse.Tache])] = depot.notes.compactMap { n in
            let l = Analyse.taches(n.body).filter {
                switch f {
                case .aFaire: return !$0.faite
                case .faites: return $0.faite
                case .toutes: return true
                }
            }
            return l.isEmpty ? nil : (n, l)
        }
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 8) {
                ForEach(filtres, id: \.1) { v, nom in
                    Button { depot.filtreTaches = v } label: {
                        Text(nom).font(.system(size: 14)).foregroundStyle(f == v ? P.texteFort : P.texte)
                            .padding(.horizontal, 14).padding(.vertical, 7)
                            .background(f == v ? P.choisi : P.surface, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
            }
            // The progress bar (done / all).
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(P.surface)
                    Capsule().fill(P.succes).frame(width: g.size.width * pct)
                }
            }
            .frame(height: 6)
            HStack(spacing: 8) {
                Image(systemName: Icone.plus).font(.system(size: 15)).foregroundStyle(P.textePale)
                TextField("", text: $nouvelle, prompt: Text(t("Nouvelle tâche…")).foregroundStyle(P.textePale))
                    .font(.system(size: 15)).foregroundStyle(P.texteFort).tint(P.accent)
                    .submitLabel(.done)
                    .onSubmit {
                        let x = nouvelle.trimmingCharacters(in: .whitespacesAndNewlines)
                        if !x.isEmpty { depot.ajouterTache(x) }
                        nouvelle = ""
                    }
            }
            .padding(.horizontal, 14)
            .champRond()
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    if groupes.isEmpty {
                        Text(f == .faites ? t("Aucune tâche faite pour l'instant") : t("Rien à faire. Bravo!"))
                            .font(.system(size: 15)).foregroundStyle(P.textePale).padding(8)
                    }
                    ForEach(groupes, id: \.0.id) { n, l in
                        VStack(alignment: .leading, spacing: 2) {
                            Button { depot.ouvrir(n.id) } label: {
                                HStack(spacing: 8) {
                                    Image(systemName: Icone.carnet).font(.system(size: 14)).foregroundStyle(P.icone)
                                    Text(n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche)
                                        .font(.system(size: 16, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
                                }
                                .padding(4)
                            }
                            .buttonStyle(.plain)
                            ForEach(l, id: \.self) { tache in RangeeTache(tache: tache) { depot.basculerTache(n.id, tache.ligne) } }
                        }
                    }
                    Spacer().frame(height: 150)
                }
            }
            .scrollDismissesKeyboard(.immediately)
        }
        .padding(.horizontal, 14).padding(.top, 14)
        .background(P.fil)
    }
}

// MARK: - timeline

/// An item of the timeline: a month's title, a day's, or a note's card.
enum ElementTemps: Identifiable, Hashable {
    case mois(Int, Int)
    case jour(Jour)
    case carte(Note)

    var id: String {
        switch self {
        case .mois(let a, let m): return "m\(a)-\(m)"
        case .jour(let j): return "j\(j)"
        case .carte(let n): return "c" + n.id
        }
    }
}

/// A month in the timeline: its title's index in the list and its note count.
struct Repere: Equatable {
    let index: Int
    let annee: Int
    let mois: Int
    let nombre: Int
}

/// Notes by month and day, as cards (the desktop's `render_timeline`, phone
/// layout), with the month scrubber on the right edge.
struct EcranLigneDuTemps: View {
    @State private var depot = Depot.shared
    @State private var haut: String?

    var body: some View {
        let (elements, reperes) = Self.construire(depot.notes)
        ZStack(alignment: .trailing) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if elements.isEmpty {
                        Text(t("Rien encore. Écris ta première note!")).foregroundStyle(P.textePale).padding(16)
                    }
                    ForEach(elements) { e in
                        switch e {
                        case .mois(let a, let m):
                            Text(moisLibelle(a, m).majuscule).font(.system(size: 22, weight: .bold)).foregroundStyle(P.texteFort)
                                .padding(.top, 18).padding(.bottom, 10)
                        case .jour(let j):
                            Text(jourLibelle(j)).font(.system(size: 13)).foregroundStyle(P.textePale).padding(.top, 4).padding(.bottom, 6)
                        case .carte(let n):
                            CarteTemps(n: n).padding(.bottom, 10)
                        }
                    }
                    Spacer().frame(height: 150)
                }
                .scrollTargetLayout()
                .padding(.leading, 14).padding(.trailing, 30)
            }
            .scrollPosition(id: $haut, anchor: .top)
            .scrollIndicators(.hidden)
            if reperes.count > 1 {
                GlissiereMois(haut: $haut, elements: elements, reperes: reperes)
            }
        }
        .background(P.fil)
    }

    static func construire(_ notes: [Note]) -> ([ElementTemps], [Repere]) {
        let tri = notes.sorted { $0.modified > $1.modified }
        var elements: [ElementTemps] = []
        var reperes: [Repere] = []
        var i = 0
        while i < tri.count {
            let l = Local(tri[i].modified).jour
            var duMois: [Note] = []
            while i < tri.count, Local(tri[i].modified).jour.mois == l.mois, Local(tri[i].modified).jour.annee == l.annee {
                duMois.append(tri[i]); i += 1
            }
            reperes.append(Repere(index: elements.count, annee: l.annee, mois: l.mois, nombre: duMois.count))
            elements.append(.mois(l.annee, l.mois))
            var dernier: Jour?
            for n in duMois {
                let j = Local(n.modified).jour
                if j != dernier { elements.append(.jour(j)); dernier = j }
                elements.append(.carte(n))
            }
        }
        return (elements, reperes)
    }
}

struct CarteTemps: View {
    let n: Note
    @State private var depot = Depot.shared

    var body: some View {
        let lignes = Analyse.lignes(Secrets.masquer(n.body, n.secretsYes)).map { $0.rogne }
            .filter { !$0.isEmpty && !$0.hasPrefix("![") && !$0.hasPrefix("# ") }
            .prefix(3).map { String($0.prefix(140)) }
        let tags = Analyse.hashtags(n.body)
        let taches = Analyse.taches(n.body)
        let mots = Analyse.mots(n.body)
        let vignettes = (depot.images[n.id] ?? []).prefix(3)
        Button { depot.ouvrir(n.id) } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche)
                        .font(.system(size: 16, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
                    Spacer(minLength: 0)
                    Text(heure(n.modified)).font(.system(size: 12)).foregroundStyle(P.textePale)
                }
                ForEach(Array(lignes.enumerated()), id: \.offset) { _, l in
                    Text(l).font(.system(size: 14)).foregroundStyle(P.apercu).lineLimit(1)
                }
                if !vignettes.isEmpty {
                    HStack(spacing: 6) {
                        ForEach(Array(vignettes)) { i in
                            Vignette(info: i, cote: 256).frame(width: 84, height: 64)
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                        }
                    }
                    .padding(.top, 4)
                }
                FlowLayout(espace: 8) {
                    ForEach(tags.prefix(6), id: \.self) { Text("#\($0)").foregroundStyle(P.tag) }
                    if !n.folder.isEmpty { Text(n.folder).foregroundStyle(P.textePale) }
                    if !taches.isEmpty { Text("✓ \(taches.filter(\.faite).count)/\(taches.count)").foregroundStyle(P.succes) }
                    Text(fe("\(mots) mots", "\(mots) words")).foregroundStyle(P.textePale)
                }
                .font(.system(size: 12))
                .padding(.top, 4)
            }
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .carte(12)
        }
        .buttonStyle(.plain)
    }
}

/// Items in rows that wrap (Compose's FlowRow).
struct FlowLayout: Layout {
    var espace: CGFloat = 8
    var interligne: CGFloat = 4

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let l = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, hLigne: CGFloat = 0, largeur: CGFloat = 0
        for s in subviews {
            let t = s.sizeThatFits(.unspecified)
            if x > 0 && x + t.width > l { y += hLigne + interligne; x = 0; hLigne = 0 }
            x += t.width + espace
            largeur = max(largeur, x - espace)
            hLigne = max(hLigne, t.height)
        }
        return CGSize(width: min(largeur, l), height: y + hLigne)
    }

    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = b.minX, y = b.minY, hLigne: CGFloat = 0
        for s in subviews {
            let t = s.sizeThatFits(.unspecified)
            if x > b.minX && x + t.width > b.maxX { y += hLigne + interligne; x = b.minX; hLigne = 0 }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(t))
            x += t.width + espace
            hLigne = max(hLigne, t.height)
        }
    }
}

/// The timeline's scrubber, like Google Photos' (Android's `GlissiereMois`): a
/// column of blue month lines (longer when the month was busy) with the years
/// as dots, along the right edge. Touch or drag anywhere on it: the list
/// follows the finger, a blue bubble shows the month, and the phone ticks at
/// each new month.
struct GlissiereMois: View {
    @Binding var haut: String?
    let elements: [ElementTemps]
    let reperes: [Repere]
    @State private var doigt: CGFloat?
    @State private var dernier: Repere?
    private let tic = UISelectionFeedbackGenerator()

    var body: some View {
        let total = elements.count + 1
        let maxNombre = max(1, reperes.map(\.nombre).max() ?? 1)
        let premier = haut.flatMap { id in elements.firstIndex { $0.id == id } } ?? 0
        let position = doigt ?? CGFloat(premier) / CGFloat(max(1, total - 1))
        let actif = doigt != nil
        GeometryReader { g in
            let h = g.size.height
            let w = g.size.width
            ZStack(alignment: .topTrailing) {
                Canvas { ctx, taille in
                    var annee = -1
                    for r in reperes {
                        let y = CGFloat(r.index) / CGFloat(total - 1) * taille.height
                        let l = min(4 + CGFloat(r.nombre) / CGFloat(maxNombre) * 14, taille.width - 4)
                        let proche = actif && dernier == r
                        var p = Path()
                        p.move(to: CGPoint(x: taille.width - 3 - l, y: y))
                        p.addLine(to: CGPoint(x: taille.width - 3, y: y))
                        ctx.stroke(p, with: .color(proche ? P.tag : P.accent.opacity(actif ? 0.9 : 0.55)),
                                   style: StrokeStyle(lineWidth: proche ? 3 : 1.5, lineCap: .round))
                        if r.annee != annee {
                            annee = r.annee
                            ctx.fill(Path(ellipseIn: CGRect(x: taille.width - 3 - 1.8, y: y - 1.8, width: 3.6, height: 3.6)), with: .color(P.textePale))
                        }
                    }
                }
                // The thumb: where you are.
                RoundedRectangle(cornerRadius: 3).fill(actif ? Color.white : P.accent)
                    .frame(width: 6, height: 28)
                    .offset(y: position * h - 14)
            }
            .frame(width: w, height: h)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { v in aller(v.location.y, h, total) }
                    .onEnded { _ in withAnimation(.easeOut(duration: 0.2)) { doigt = nil } }
            )
            .overlay(alignment: .topTrailing) {
                // The bubble with the month, beside the finger.
                if actif, let r = dernier ?? repereA(position, total) {
                    VStack(alignment: .trailing, spacing: 1) {
                        Text((Langue.anglais ? MONTHS[r.mois - 1] : MOIS[r.mois - 1]).majuscule)
                            .font(.system(size: 18, weight: .bold)).foregroundStyle(.white)
                        Text("\(r.annee) · " + fe("\(r.nombre) note" + (r.nombre > 1 ? "s" : ""), "\(r.nombre) notes"))
                            .font(.system(size: 12)).foregroundStyle(.white.opacity(0.85))
                    }
                    .padding(.horizontal, 16).padding(.vertical, 8)
                    .background(P.accent, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .shadow(color: .black.opacity(0.45), radius: 12, y: 4)
                    .fixedSize()
                    .offset(x: -58, y: position * h - 10)
                    .allowsHitTesting(false)
                }
            }
        }
        .frame(width: actif ? 46 : 26)
        .padding(.vertical, 12)
        .animation(.easeOut(duration: 0.15), value: actif)
        .onAppear {
            tic.prepare()
            #if DEBUG
            if let f = Essai.glissiere {
                // Held there: the bubble shows, and the list has followed the finger.
                doigt = f
                dernier = repereA(f, elements.count + 1)
                let i = min(elements.count - 1, Int(f * CGFloat(elements.count)))
                if i >= 0 { DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { haut = elements[i].id } }
            }
            #endif
        }
    }

    /// Fraction of the list → the month under it.
    private func repereA(_ f: CGFloat, _ total: Int) -> Repere? {
        let cible = Int(min(max(f, 0), 1) * CGFloat(total - 1))
        return reperes.last { $0.index <= cible } ?? reperes.first
    }

    private func aller(_ y: CGFloat, _ h: CGFloat, _ total: Int) {
        let f = min(max(y / max(h, 1), 0), 1)
        doigt = f
        let r = repereA(f, total)
        if r != dernier {
            dernier = r
            tic.selectionChanged()
            tic.prepare()
        }
        let i = min(elements.count - 1, Int(f * CGFloat(total - 1)))
        if i >= 0 { haut = elements[i].id }
    }
}

// MARK: - photos

/// Every picture as a grid, searchable by its words and its note.
struct EcranPhotos: View {
    @State private var depot = Depot.shared
    @State private var q = ""
    @State private var ouverte: ImageInfo?

    var body: some View {
        let parNote = Dictionary(depot.notes.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        let toutes = depot.images.values.flatMap { $0 }.filter { parNote[$0.noteId] != nil }.sorted { $0.created > $1.created }
        let f = q.trimmingCharacters(in: .whitespaces).lowercased()
        let photos = toutes.filter { i in
            f.isEmpty || i.words.contains { $0.contains(f) } || (parNote[i.noteId]?.titreAffiche.lowercased().contains(f) ?? false)
        }
        VStack(spacing: 0) {
            ChampFiltre(texte: $q, indication: t("Chercher (mots, note…)")).padding(.vertical, 12)
            if photos.isEmpty {
                Text(toutes.isEmpty ? t("Aucune photo. Ajoute-en une dans une note (bouton image en haut).") : t("Aucun résultat"))
                    .font(.system(size: 14)).foregroundStyle(P.textePale).padding(16)
            }
            ScrollView {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 3), spacing: 6) {
                    ForEach(photos) { i in
                        Vignette(info: i, cote: 360)
                            .aspectRatio(1, contentMode: .fit)
                            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            .contentShape(Rectangle())
                            .onTapGesture { ouverte = i }
                    }
                }
                Spacer().frame(height: 150)
            }
        }
        .padding(.horizontal, 14)
        .background(P.fil)
        .sheet(item: $ouverte) { i in
            Visionneuse(id: i.id, noteId: i.noteId)
                .presentationDetents([.large])
                .presentationBackground(P.menu)
        }
    }
}

/// A picture full size: its note, its words (add or remove), open the note.
struct Visionneuse: View {
    let id: String
    let noteId: String
    @State private var depot = Depot.shared
    @State private var mot = ""
    @Environment(\.dismiss) private var fermer

    var body: some View {
        let note = depot.notes.first { $0.id == noteId }
        if let info = depot.images[noteId]?.first(where: { $0.id == id }) {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    Vignette(info: info, ajuster: true).clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    Text(note?.titreAffiche ?? "").font(.system(size: 16, weight: .semibold)).foregroundStyle(P.texteFort)
                    FlowLayout(espace: 6, interligne: 6) {
                        ForEach(info.words, id: \.self) { w in
                            Button {
                                var x = info
                                x.words.removeAll { $0 == w }
                                depot.mettreAJourImage(x)
                            } label: {
                                Text("#\(w)  ✕").font(.system(size: 13)).foregroundStyle(P.texteFort)
                                    .padding(.horizontal, 9).padding(.vertical, 3)
                                    .background(Color.black.opacity(0.45), in: Capsule())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    HStack(spacing: 8) {
                        ChampTexte(texte: $mot, indication: t("Ajouter un mot…"))
                        Bouton(libelle: t("Ajouter"), primaire: true) {
                            let w = mot.trimmingCharacters(in: .whitespaces).rognerDebut("#").lowercased()
                            if !w.isEmpty && !info.words.contains(w) {
                                var x = info
                                x.words.append(w)
                                depot.mettreAJourImage(x)
                            }
                            mot = ""
                        }
                    }
                    HStack {
                        Spacer()
                        if let note {
                            Button(t("Ouvrir la note")) {
                                fermer()
                                depot.ouvrir(note.id)
                            }
                            .foregroundStyle(P.accent)
                        }
                        Button(t("Fermer")) { fermer() }.foregroundStyle(P.texte).padding(.leading, 12)
                    }
                    .font(.system(size: 15))
                }
                .padding(16)
            }
        }
    }
}

// MARK: - trash

/// « Corbeille »: restore, or delete for good (each asks first). The top bar empties it.
struct EcranCorbeille: View {
    @State private var depot = Depot.shared
    @State private var purger: Confirmation?

    var body: some View {
        let notes = depot.corbeille
        Group {
            if notes.isEmpty {
                VStack(spacing: 12) {
                    Image(systemName: Icone.corbeille).font(.system(size: 40)).foregroundStyle(P.textePale)
                    Text(t("La corbeille est vide.")).font(.system(size: 15)).foregroundStyle(P.textePale)
                    Spacer()
                }
                .padding(.top, 80)
                .frame(maxWidth: .infinity)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 8) {
                        Text(fe("\(notes.count) note(s) · à restaurer, ou à supprimer pour toujours.", "\(notes.count) note(s) · restore them, or delete them forever."))
                            .font(.system(size: 13)).foregroundStyle(P.textePale).padding(.leading, 6).padding(.top, 12).padding(.bottom, 4)
                        ForEach(notes) { n in
                            HStack(spacing: 10) {
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche)
                                        .font(.system(size: 16, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
                                    let apercu = Secrets.masquer(n.body, n.secretsYes).split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
                                    if !apercu.isEmpty {
                                        Text(String(apercu.prefix(160))).font(.system(size: 13)).foregroundStyle(P.textePale).lineLimit(1)
                                    }
                                    Text(fe("supprimée ", "deleted ") + dateLongue(n.modified)).font(.system(size: 12)).foregroundStyle(P.textePale)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                Bouton(libelle: t("Restaurer"), primaire: true) { depot.restaurer(n.id) }
                                IconeBouton(icone: Icone.corbeille, description: t("Supprimer pour toujours"), teinte: P.danger, taille: 17) {
                                    purger = Confirmation(
                                        titre: t("Supprimer pour toujours ?"),
                                        texte: fe("« \(n.titreAffiche) » sera supprimée sur tous tes appareils. Impossible d'annuler.",
                                                  "“\(n.titreAffiche)” will be deleted on every device. This can't be undone."),
                                        action: t("Supprimer")
                                    ) { depot.purger(n.id) }
                                }
                            }
                            .padding(14)
                            .carte(12)
                        }
                        Spacer().frame(height: 40)
                    }
                    .padding(.horizontal, 14)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(P.fil)
        .confirmation($purger)
    }
}
