import AppIntents
import SwiftUI
import WidgetKit

/// The home screen widgets, as Android's: a + for a quick note, the due tasks
/// and the open loops, in the app's theme and language. They show what the app
/// last wrote (Partage); a task becomes late on its own, so they are drawn
/// again every half hour.
@main
struct CalepinWidgets: WidgetBundle {
    var body: some Widget {
        WidgetNote()
        WidgetEcheances()
        WidgetBoucles()
    }
}

struct Entree: TimelineEntry {
    let date: Date
    let etat: Partage.Etat?
}

struct Fournisseur: TimelineProvider {
    func placeholder(in context: Context) -> Entree { Entree(date: .now, etat: Self.exemple) }

    func getSnapshot(in context: Context, completion: @escaping (Entree) -> Void) {
        completion(Entree(date: .now, etat: context.isPreview ? Self.exemple : Self.lire()))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<Entree>) -> Void) {
        completion(Timeline(entries: [Entree(date: .now, etat: Self.lire())], policy: .after(.now.addingTimeInterval(1800))))
    }

    /// What the app wrote, without what was settled here since.
    static func lire() -> Partage.Etat? {
        guard var e = Partage.etat() else { return nil }
        appliquerReglages(e)
        for g in Partage.gestes() {
            if g.boucle {
                if let k = e.boucles.firstIndex(where: { $0.note == g.note && $0.ligne == g.ligne && $0.texte == g.texte }) { e.boucles.remove(at: k) }
            } else if let k = e.taches.firstIndex(where: { $0.note == g.note && $0.ligne == g.ligne && $0.texte == g.texte }) {
                e.taches.remove(at: k)
            }
        }
        return e
    }

    private static func appliquerReglages(_ e: Partage.Etat) {
        if Langue.anglais != e.anglais { Langue.shared.choisir(e.anglais ? "en" : "fr") }
        if let th = ThemeApp(rawValue: e.theme), th != Apparence.shared.theme { Apparence.shared.choisir(th) }
    }

    /// The widget gallery's made-up content.
    static var exemple: Partage.Etat {
        Partage.Etat(
            anglais: Langue.anglais, theme: "sombre", iconeBlanche: false,
            taches: [
                .init(note: "", titre: fe("Maison", "Home"), ligne: 0, texte: fe("Appeler le dentiste demain", "Call the dentist tomorrow")),
                .init(note: "", titre: fe("Travail", "Work"), ligne: 1, texte: fe("Envoyer la soumission vendredi", "Send the quote friday")),
                .init(note: "", titre: fe("Épicerie", "Groceries"), ligne: 2, texte: fe("Acheter du café", "Buy coffee")),
            ],
            boucles: [
                .init(note: "", ligne: 0, texte: fe("Julie doit me revenir pour le chalet", "Julie will get back to me about the cabin"), meta: fe("En attente · Julie", "Waiting · Julie")),
                .init(note: "", ligne: 1, texte: fe("Je dois confirmer la réservation", "I need to confirm the booking"), meta: fe("Promis · Vacances", "Promised · Vacation")),
            ])
    }
}

/// The box of a task, the check of a loop: settled without opening the app,
/// which applies it to the note when it comes back.
struct Regler: AppIntent {
    static var title: LocalizedStringResource = "Régler"
    static var isDiscoverable: Bool { false }

    @Parameter(title: "Note") var note: String
    @Parameter(title: "Ligne") var ligne: Int
    @Parameter(title: "Texte") var texte: String
    @Parameter(title: "Boucle") var boucle: Bool

    init() {}
    init(_ note: String, _ ligne: Int, _ texte: String, boucle: Bool) {
        self.note = note
        self.ligne = ligne
        self.texte = texte
        self.boucle = boucle
    }

    func perform() async throws -> some IntentResult {
        if !note.isEmpty { Partage.ajouterGeste(.init(note: note, ligne: ligne, texte: texte, boucle: boucle)) }
        return .result()
    }
}

func lien(_ ou: String) -> URL { URL(string: "calepin://\(ou)")! }

// MARK: - quick note

/// « Note rapide »: the app's icon with a +; also on the lock screen.
struct WidgetNote: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "note", provider: Fournisseur()) { e in
            VueNote(blanche: e.etat?.iconeBlanche ?? false).widgetURL(lien("note-rapide"))
        }
        .configurationDisplayName("Note rapide")
        .description("Un + pour écrire une note tout de suite")
        .supportedFamilies([.systemSmall, .accessoryCircular])
    }
}

struct VueNote: View {
    let blanche: Bool
    @Environment(\.widgetFamily) private var famille

    var body: some View {
        if famille == .accessoryCircular {
            ZStack {
                AccessoryWidgetBackground()
                Image(systemName: "square.and.pencil").font(.system(size: 24, weight: .medium))
            }
            .accessibilityLabel(t("Note rapide"))
            .containerBackground(.clear, for: .widget)
        } else {
            VStack(spacing: 10) {
                Image(blanche ? "ApercuBlanche" : "ApercuSombre").resizable().frame(width: 64, height: 64)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(alignment: .bottomTrailing) {
                        Image(systemName: "plus").font(.system(size: 15, weight: .bold)).foregroundStyle(.white)
                            .frame(width: 26, height: 26).background(Color(hex: 0x2f6bff), in: Circle()).offset(x: 8, y: 8)
                    }
                Text(t("Note rapide")).font(P.police(14, weight: .semibold)).foregroundStyle(P.texteFort).lineLimit(1)
            }
            .containerBackground(P.fil, for: .widget)
        }
    }
}

// MARK: - lists

/// « Échéances »: the tasks to do, the most urgent first.
struct WidgetEcheances: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "echeances", provider: Fournisseur()) { e in VueListe(entree: e, boucles: false) }
            .configurationDisplayName("Échéances")
            .description("Tes tâches, les plus urgentes en premier")
            .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
            .contentMarginsDisabled()
    }
}

/// « Boucles ouvertes »: what the recent notes promise, await or ask.
struct WidgetBoucles: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "boucles", provider: Fournisseur()) { e in VueListe(entree: e, boucles: true) }
            .configurationDisplayName("Boucles ouvertes")
            .description("Ce que tes notes promettent, attendent ou demandent")
            .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
            .contentMarginsDisabled()
    }
}

struct RangeeWidget: Identifiable {
    let id: Int
    let note: String
    let ligne: Int
    let texte: String
    let meta: String
    var due: String?
    var retard = false
}

/// The tasks as rows: overdue first, then by date, undated last (the app's order).
func rangeesEcheances(_ taches: [Partage.Tache], _ maintenant: Date) -> [RangeeWidget] {
    let auj = Jour.de(maintenant)
    return taches.enumerated().map { ($0.offset, $0.element, Echeances.dansTexte($0.element.texte, auj)) }
        .sorted { a, b in
            switch (a.2, b.2) {
            case let (x?, y?): return x != y ? x < y : a.0 < b.0
            case (.some, nil): return true
            case (nil, .some): return false
            default: return a.0 < b.0
            }
        }
        .map { k, x, due in
            RangeeWidget(id: k, note: x.note, ligne: x.ligne, texte: x.texte, meta: x.titre, due: due.flatMap { Echeances.libelle($0, auj, Langue.anglais) },
                         retard: due.map { Echeances.enRetard($0, maintenant: maintenant) } ?? false)
        }
}

struct VueListe: View {
    let entree: Entree
    let boucles: Bool
    @Environment(\.widgetFamily) private var famille

    var body: some View {
        let rangees: [RangeeWidget] = boucles
            ? (entree.etat?.boucles ?? []).enumerated().map { RangeeWidget(id: $0.offset, note: $0.element.note, ligne: $0.element.ligne, texte: $0.element.texte, meta: $0.element.meta) }
            : rangeesEcheances(entree.etat?.taches ?? [], entree.date)
        let place = famille == .systemLarge ? 7 : famille == .systemMedium ? 2 : 2
        let app = lien(boucles ? "boucles" : "echeances")
        VStack(alignment: .leading, spacing: 6) {
            Link(destination: app) {
                HStack(spacing: 6) {
                    Image(systemName: boucles ? Icone.boucles : Icone.calendrier).foregroundStyle(P.accent)
                    Text(t(boucles ? "Boucles ouvertes" : "Échéances")).foregroundStyle(P.texteFort).lineLimit(1).minimumScaleFactor(0.8)
                    Spacer(minLength: 0)
                    if !rangees.isEmpty { Text("\(rangees.count)").foregroundStyle(P.textePale) }
                }
                .font(P.police(14, weight: .bold))
            }
            if rangees.isEmpty {
                Text(entree.etat == nil ? t("Ouvre Calepin une première fois.")
                    : t(boucles ? "Aucune boucle ouverte ces 45 derniers jours." : "Rien à faire. Tes tâches s'affichent ici."))
                    .font(P.police(13)).foregroundStyle(P.textePale).frame(maxWidth: .infinity, maxHeight: .infinity)
                    .multilineTextAlignment(.center)
            } else {
                ForEach(rangees.prefix(place)) { r in rangee(r) }
                Spacer(minLength: 0)
            }
        }
        .padding(14)
        .widgetURL(app)
        .containerBackground(P.fil, for: .widget)
    }

    private func rangee(_ r: RangeeWidget) -> some View {
        HStack(alignment: .center, spacing: 8) {
            Button(intent: Regler(r.note, r.ligne, r.texte, boucle: boucles)) {
                Image(systemName: boucles ? "checkmark.circle" : Icone.caseVide).font(P.police(18))
                    .foregroundStyle(boucles ? P.succes : P.icone).frame(width: 28, height: 34).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("\(t(boucles ? "Réglé" : "Marquer fait")) · \(r.texte)")
            Link(destination: r.note.isEmpty ? lien("echeances") : lien("note/\(r.note)")) {
                VStack(alignment: .leading, spacing: 1) {
                    Text(r.texte).font(P.police(13, weight: .medium)).foregroundStyle(P.texteFort).lineLimit(1)
                    HStack(spacing: 6) {
                        if let d = r.due { Text(d).foregroundStyle(r.retard ? Color(hex: 0xF87171) : P.accent).lineLimit(1).layoutPriority(1) }
                        if famille != .systemSmall || r.due == nil { Text(r.meta).foregroundStyle(P.textePale).lineLimit(1) }
                    }
                    .font(P.police(11))
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.horizontal, 6).padding(.vertical, 3)
        .background(P.surface, in: Forme(r: 9))
        .overlay { if let b = P.bordCarte { Forme(r: 9).stroke(b, lineWidth: 1) } }
    }
}
