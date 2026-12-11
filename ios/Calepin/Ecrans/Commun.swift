import SwiftUI

// MARK: - Bars and controls (Android's ui/Commun.kt)

/// The top bar (Jasette's BarreHaut, dark): leading button, title, actions.
struct BarreHaut<Titre: View, Actions: View>: View {
    var gauche: AnyView
    @ViewBuilder var titre: () -> Titre
    @ViewBuilder var actions: () -> Actions

    var body: some View {
        HStack(spacing: 4) {
            gauche
            titre().frame(maxWidth: .infinity, alignment: .leading)
            actions()
        }
        .padding(.horizontal, 6)
        .frame(height: 56)
        .background(P.barre)
    }
}

struct IconeBouton: View {
    let icone: String
    var description: String? = nil
    var teinte: Color = P.icone
    var taille: CGFloat = 20
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: icone)
                .font(.system(size: taille, weight: .regular))
                .foregroundStyle(teinte)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(description ?? "")
    }
}

/// Jasette's banner: a card with a colored dot, then its content.
struct Bandeau<Contenu: View>: View {
    let couleur: Color
    @ViewBuilder var contenu: () -> Contenu

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            Circle().fill(couleur).frame(width: 8, height: 8)
            contenu()
        }
        .padding(.horizontal, 14).padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .carte(14)
        .padding(.top, 4)
    }
}

/// Jasette's search field (ChampFiltre): a pill with a magnifier and a clear button.
struct ChampFiltre: View {
    @Binding var texte: String
    var indication: String = t("Rechercher")

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: Icone.chercher).font(.system(size: 16)).foregroundStyle(P.textePale)
            TextField("", text: $texte, prompt: Text(indication).foregroundStyle(P.textePale))
                .font(.system(size: 15)).foregroundStyle(P.texteFort).tint(P.accent)
                .autocorrectionDisabled().textInputAutocapitalization(.never)
            if !texte.isEmpty {
                Button { texte = "" } label: {
                    Image(systemName: Icone.fermer).font(.system(size: 14)).foregroundStyle(P.textePale)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("Effacer"))
            }
        }
        .padding(.horizontal, 12)
        .champRond()
    }
}

/// A single-line field in the same pill (settings: address, code).
struct ChampTexte: View {
    @Binding var texte: String
    let indication: String
    var clavier: UIKeyboardType = .default

    var body: some View {
        TextField("", text: $texte, prompt: Text(indication).foregroundStyle(P.textePale))
            .font(.system(size: 15)).foregroundStyle(P.texteFort).tint(P.accent)
            .keyboardType(clavier)
            .autocorrectionDisabled().textInputAutocapitalization(.never)
            .padding(.horizontal, 16)
            .champSurface()
    }
}

/// The desktop's segmented switch (Notes | Échéances, Note | Tâches).
struct Segments<Contenu: View>: View {
    @ViewBuilder var contenu: () -> Contenu
    var body: some View {
        HStack(spacing: 4) { contenu() }
            .padding(3)
            .background(P.surface, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

struct Segment: View {
    let icone: String
    let libelle: String
    let choisi: Bool
    var badge: Int = 0
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: icone).font(.system(size: 14)).foregroundStyle(choisi ? P.texteFort : P.icone)
                Text(libelle).font(.system(size: 14)).foregroundStyle(choisi ? P.texteFort : P.texte).lineLimit(1)
                if badge > 0 {
                    Text("\(badge)").font(.system(size: 11, weight: .bold)).foregroundStyle(P.texteFort)
                        .padding(.horizontal, 6).padding(.vertical, 1)
                        .background(P.danger, in: Capsule())
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 8)
            .background(choisi ? P.choisi : P.liste, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// The desktop's small button: accent (primary) or gray, rounded 8.
struct Bouton: View {
    let libelle: String
    var primaire = false
    var couleurTexte: Color = P.texteFort
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(libelle).font(.system(size: 14)).foregroundStyle(couleurTexte).lineLimit(1)
                .padding(.horizontal, 14).padding(.vertical, 8)
                .background(primaire ? P.accent : P.choisi, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
        }
        .buttonStyle(.plain)
    }
}

/// Jasette's deadline chip: accent, a softer red once past (« 📅 demain 17 h »).
struct PuceEcheance: View {
    let due: String
    var taille: CGFloat = 13

    var body: some View {
        if let texte = Echeances.libelle(due, Jour.aujourdhui, Langue.anglais) {
            let couleur = Echeances.enRetard(due) ? Color(hex: 0xF87171) : P.accent
            Text(texte)
                .font(.system(size: taille * 0.95, weight: .semibold))
                .foregroundStyle(couleur)
                .lineLimit(1)
                .padding(.horizontal, 8).padding(.vertical, 2)
                .background(couleur.opacity(0.12), in: Capsule())
                .overlay(Capsule().stroke(couleur.opacity(0.35), lineWidth: 1))
        }
    }
}

/// A section title in capitals (the desktop's `section_title`).
struct TitreSection: View {
    let texte: String
    var couleur: Color = P.textePale
    var body: some View {
        Text(texte.uppercased()).font(.system(size: 11, weight: .bold)).foregroundStyle(couleur)
            .padding(.leading, 10).padding(.top, 12).padding(.bottom, 4)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The floating « + » (Android's BoutonNouveau): clear glass tinted with the accent.
struct BoutonNouveau: View {
    let action: () -> Void
    @State private var presse = false

    var body: some View {
        Button(action: action) {
            Image(systemName: Icone.plus).font(.system(size: 24, weight: .semibold)).foregroundStyle(.white)
                .frame(width: 56, height: 56)
                .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .background(P.accent.opacity(0.35), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .fill(LinearGradient(colors: [.white.opacity(0.22), .clear], startPoint: .top, endPoint: .center))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .stroke(LinearGradient(colors: [.white.opacity(0.45), .white.opacity(0.08), .white.opacity(0.18)],
                                               startPoint: .top, endPoint: .bottom), lineWidth: 1)
                )
                .shadow(color: .black.opacity(0.4), radius: 8, y: 3)
        }
        .buttonStyle(Rebond())
        .accessibilityLabel(t("Nouvelle note"))
    }
}

/// Pressed: a little smaller, with a spring.
struct Rebond: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.9 : 1)
            .animation(.spring(response: 0.3, dampingFraction: 0.55), value: configuration.isPressed)
    }
}

// MARK: - Dates (the desktop's short_date, day_label, month_label)

let MOIS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]
let MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
private let JOURS = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]
private let DAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]

struct Local {
    let jour: Jour
    let heure: Int
    let minute: Int

    init(_ ms: Int64) {
        let d = Date(timeIntervalSince1970: TimeInterval(ms) / 1000)
        let c = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: d)
        jour = Jour(annee: c.year!, mois: c.month!, jour: c.day!)
        heure = c.hour!
        minute = c.minute!
    }
}

/// The list's date: the time today, otherwise « 11 déce » / « Dec 11 ».
func dateCourte(_ ms: Int64) -> String {
    let d = Local(ms)
    if d.jour == Jour.aujourdhui { return "\(deuxChiffres(d.heure)):\(deuxChiffres(d.minute))" }
    return Langue.anglais ? "\(MONTHS[d.jour.mois - 1].prefix(3)) \(d.jour.jour)" : "\(d.jour.jour) \(MOIS[d.jour.mois - 1].prefix(4))"
}

func dateLongue(_ ms: Int64) -> String {
    let d = Local(ms)
    return "\(d.jour) \(deuxChiffres(d.heure)):\(deuxChiffres(d.minute))"
}

func heure(_ ms: Int64) -> String {
    let d = Local(ms)
    return "\(deuxChiffres(d.heure)):\(deuxChiffres(d.minute))"
}

func moisLibelle(_ annee: Int, _ mois: Int) -> String {
    Langue.anglais ? "\(MONTHS[mois - 1]) \(annee)" : "\(MOIS[mois - 1]) \(annee)"
}

func jourLibelle(_ d: Jour) -> String {
    let auj = Jour.aujourdhui
    if d == auj { return t("Aujourd'hui") }
    if d == auj.plus(-1) { return t("Hier") }
    let wd = d.jourSemaine - 1
    return Langue.anglais ? "\(DAYS[wd]), \(MONTHS[d.mois - 1]) \(d.jour)" : "\(JOURS[wd]) \(d.jour) \(MOIS[d.mois - 1])"
}

/// 12 345 (no-break space in French, comma in English).
func entier(_ n: Int) -> String {
    let s = String(n)
    let sep: Character = Langue.anglais ? "," : "\u{202F}"
    var out = ""
    for (i, ch) in s.enumerated() {
        if i > 0 && (s.count - i) % 3 == 0 { out.append(sep) }
        out.append(ch)
    }
    return out
}

extension String {
    var majuscule: String { prefix(1).uppercased() + dropFirst() }
}

/// A confirmation (Jasette's PoubelleUi): the action in red.
struct Confirmation: Identifiable {
    let id = UUID()
    let titre: String
    let texte: String
    let action: String
    let faire: () -> Void
}

extension View {
    func confirmation(_ c: Binding<Confirmation?>) -> some View {
        alert(c.wrappedValue?.titre ?? "", isPresented: Binding(get: { c.wrappedValue != nil }, set: { if !$0 { c.wrappedValue = nil } }),
              presenting: c.wrappedValue) { x in
            Button(x.action, role: .destructive) { x.faire() }
            Button(t("Annuler"), role: .cancel) {}
        } message: { x in
            Text(x.texte)
        }
    }
}
