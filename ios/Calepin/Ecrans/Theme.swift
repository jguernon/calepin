import SwiftUI
import UIKit

// Jasette's three themes, as on the desktop (src/ui/theme.rs) and Android
// (ui/Theme.kt): « Sombre » (dark, the default, Jasette's `sombre()`), « Clair »
// (Jasette's glass colors laid flat on its lavender background) and « EGA »
// (Jasette's EGA: black, 16 EGA colors, square corners, hard shadows, IBM font).

extension Color {
    init(hex: UInt32, alpha: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xff) / 255, green: Double((hex >> 8) & 0xff) / 255,
                  blue: Double(hex & 0xff) / 255, opacity: alpha)
    }
}

extension UIColor {
    convenience init(hex: UInt32, alpha: CGFloat = 1) {
        self.init(red: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255,
                  blue: CGFloat(hex & 0xff) / 255, alpha: alpha)
    }
}

/// The themes, kept in the "theme" setting by their id.
enum ThemeApp: String, CaseIterable {
    case sombre, clair, ega
}

/// A theme's colors under Jasette's names.
struct Palette {
    let theme: ThemeApp
    let fond, barre, liste, fil, surface, champ, choisi, traitFin, menu: UInt32
    let texteFort, texte, textePale, apercu, icone, accent, accentPlein, surAccent, expediteur: UInt32
    let trouve, danger, succes, averti, fondChampSurface, bordChampSurface: UInt32
    /// The border of cards (gray in EGA, none otherwise).
    let bordCarte: UInt32?
}

private let SOMBRE = Palette(
    theme: .sombre, fond: 0x1c1c1e, barre: 0x1c1c1e, liste: 0x252527, fil: 0x000000, surface: 0x2c2c2e,
    champ: 0x333336, choisi: 0x3a3a3c, traitFin: 0x333335, menu: 0x2c2c2e,
    texteFort: 0xffffff, texte: 0xc7c7cc, textePale: 0x8e8e93, apercu: 0xa0a0a5, icone: 0xa0a0a5,
    accent: 0x2f6bff, accentPlein: 0x2f6bff, surAccent: 0xffffff, expediteur: 0xf08a6c,
    trouve: 0xffd60a, danger: 0xff453a, succes: 0x30d158, averti: 0xd97706,
    fondChampSurface: 0x3a3a3c, bordChampSurface: 0x4a4a4e, bordCarte: nil)

/// Jasette's glass (lavender tint), flattened on its background #ebe9f5, the thread white.
private let CLAIR = Palette(
    theme: .clair, fond: 0xebe9f5, barre: 0xebe9f5, liste: 0xf5f4fa, fil: 0xffffff, surface: 0xf2f1f8,
    champ: 0xe4e2ee, choisi: 0xdcd9ec, traitFin: 0xdddbe8, menu: 0xffffff,
    texteFort: 0x262628, texte: 0x6a6a72, textePale: 0x9a9a9d, apercu: 0x6a6a72, icone: 0x6a6a72,
    accent: 0x3b82f6, accentPlein: 0x3b82f6, surAccent: 0xffffff, expediteur: 0x8b5cf6,
    trouve: 0xfbbf24, danger: 0xdc2626, succes: 0x16a34a, averti: 0xd97706,
    fondChampSurface: 0xebe9f5, bordChampSurface: 0xd6d4e0, bordCarte: nil)

// The exact EGA palette (IBM EGA adapter, like ega-theme.css and Jasette).
let EGA_NOIR: UInt32 = 0x000000
let EGA_BLEU: UInt32 = 0x0000aa
let EGA_GRIS_CLAIR: UInt32 = 0xaaaaaa
let EGA_GRIS: UInt32 = 0x555555
let EGA_CYAN_VIF: UInt32 = 0x55ffff
let EGA_JAUNE: UInt32 = 0xffff55

/// Claude Desktop's EGA, as Jasette's: black, light gray text, yellow hashtags,
/// selection white on blue, gray lines, bright cyan accent, blue fills.
private let EGA = Palette(
    theme: .ega, fond: EGA_NOIR, barre: EGA_NOIR, liste: EGA_NOIR, fil: EGA_NOIR, surface: EGA_NOIR,
    champ: EGA_NOIR, choisi: EGA_BLEU, traitFin: EGA_GRIS, menu: EGA_NOIR,
    texteFort: 0xffffff, texte: EGA_GRIS_CLAIR, textePale: EGA_GRIS_CLAIR, apercu: EGA_GRIS_CLAIR, icone: EGA_GRIS_CLAIR,
    accent: EGA_CYAN_VIF, accentPlein: EGA_BLEU, surAccent: 0xffffff, expediteur: EGA_JAUNE,
    trouve: EGA_JAUNE, danger: 0xff5555, succes: 0x55ff55, averti: 0xaa5500,
    fondChampSurface: EGA_NOIR, bordChampSurface: EGA_GRIS, bordCarte: EGA_GRIS)

/// The PostScript name of the IBM VGA 8x16 font (PxPlus, CC BY-SA 4.0), EGA's (Jasette's).
let POLICE_IBM = "PxPlus_IBM_VGA_8x16"

/// The chosen theme, kept in UserDefaults like the language. Observable:
/// a view reading a `P` color is redrawn when it changes.
@Observable
final class Apparence {
    static let shared = Apparence()
    private static let cle = "theme"

    private(set) var theme: ThemeApp

    init() {
        theme = ThemeApp(rawValue: UserDefaults.standard.string(forKey: Apparence.cle) ?? "") ?? .sombre
    }

    func choisir(_ t: ThemeApp) {
        theme = t
        UserDefaults.standard.set(t.rawValue, forKey: Apparence.cle)
    }

    var palette: Palette {
        switch theme {
        case .sombre: return SOMBRE
        case .clair: return CLAIR
        case .ega: return EGA
        }
    }
}

/// The current palette under Jasette's names (`P.fond`, `P.accent`…).
/// `expediteur` (a group's sender name in Jasette) is the hashtag color.
enum P {
    private static var p: Palette { Apparence.shared.palette }
    static var fond: Color { Color(hex: p.fond) }
    static var barre: Color { Color(hex: p.barre) }
    static var liste: Color { Color(hex: p.liste) }
    static var fil: Color { Color(hex: p.fil) }
    static var surface: Color { Color(hex: p.surface) }
    static var champ: Color { Color(hex: p.champ) }
    static var choisi: Color { Color(hex: p.choisi) }
    static var traitFin: Color { Color(hex: p.traitFin) }
    static var menu: Color { Color(hex: p.menu) }
    static var texteFort: Color { Color(hex: p.texteFort) }
    static var texte: Color { Color(hex: p.texte) }
    static var textePale: Color { Color(hex: p.textePale) }
    static var apercu: Color { Color(hex: p.apercu) }
    static var icone: Color { Color(hex: p.icone) }
    static var accent: Color { Color(hex: p.accent) }
    /// The flat accent under `surAccent` text (buttons, the month bubble): blue in EGA.
    static var accentPlein: Color { Color(hex: p.accentPlein) }
    static var surAccent: Color { Color(hex: p.surAccent) }
    static var expediteur: Color { Color(hex: p.expediteur) }
    /// Hashtags: Jasette's group sender color, as on the desktop.
    static var tag: Color { expediteur }
    static var trouve: Color { Color(hex: p.trouve) }
    static var danger: Color { Color(hex: p.danger) }
    static var succes: Color { Color(hex: p.succes) }
    static var averti: Color { Color(hex: p.averti) }
    /// A field on a raised surface (card, dialog): set apart, with a border.
    static var fondChampSurface: Color { Color(hex: p.fondChampSurface) }
    static var bordChampSurface: Color { Color(hex: p.bordChampSurface) }
    static var bordCarte: Color? { p.bordCarte.map { Color(hex: $0) } }
    static var ega: Bool { p.theme == .ega }
    static var clair: Bool { p.theme == .clair }
    /// Square corners: EGA.
    static var carre: Bool { ega }
    /// Light or dark: the system's controls and materials follow.
    static var schema: ColorScheme { clair ? .light : .dark }
    /// A text font of [taille] points: the system's, or IBM VGA 8x16 in EGA (as Jasette).
    static func police(_ taille: CGFloat, weight poids: Font.Weight = .regular) -> Font {
        ega ? .custom(POLICE_IBM, size: taille * 1.05) : .system(size: taille, weight: poids)
    }

    enum U {
        private static var p: Palette { Apparence.shared.palette }
        static var texte: UIColor { UIColor(hex: p.texte) }
        static var textePale: UIColor { UIColor(hex: p.textePale) }
        static var texteFort: UIColor { UIColor(hex: p.texteFort) }
        static var accent: UIColor { UIColor(hex: p.theme == .ega ? EGA_JAUNE : p.accent) }
        static var tag: UIColor { UIColor(hex: p.expediteur) }
        static var champ: UIColor { UIColor(hex: p.champ) }
        static var surface: UIColor { UIColor(hex: p.surface) }
        static var fil: UIColor { UIColor(hex: p.fil) }
        static var icone: UIColor { UIColor(hex: p.icone) }
        /// The editor's font: the system's, or IBM VGA in EGA.
        static func police(_ taille: CGFloat, weight poids: UIFont.Weight = .regular) -> UIFont {
            if p.theme == .ega, let f = UIFont(name: POLICE_IBM, size: taille * 1.05) { return f }
            return UIFont.systemFont(ofSize: taille, weight: poids)
        }
    }
}

/// A rounded rectangle of radius [r]; square in EGA.
struct Forme: Shape {
    var r: CGFloat
    func path(in rect: CGRect) -> Path {
        P.carre ? Path(rect) : RoundedRectangle(cornerRadius: r, style: .continuous).path(in: rect)
    }
}

/// A pill; square in EGA.
struct Pilule: Shape {
    func path(in rect: CGRect) -> Path {
        P.carre ? Path(rect) : Capsule().path(in: rect)
    }
}

/// A dot; square in EGA.
struct Rond: Shape {
    func path(in rect: CGRect) -> Path {
        P.carre ? Path(rect) : Circle().path(in: rect)
    }
}

extension View {
    /// A soft shadow, or in EGA the hard gray drop shadow (no blur).
    func ombre(_ couleur: Color, rayon: CGFloat, y: CGFloat, decalage: CGFloat = 3) -> some View {
        Group {
            if P.ega {
                shadow(color: Color(hex: EGA_GRIS), radius: 0, x: decalage, y: decalage)
            } else {
                shadow(color: couleur, radius: rayon, y: y)
            }
        }
    }
}

/// A frosted background: the system material, or opaque black in EGA (no blur, as Jasette).
struct Givre: View {
    var body: some View {
        if P.ega { Rectangle().fill(Color(hex: EGA_NOIR)) } else { Rectangle().fill(.ultraThinMaterial) }
    }
}

/// The icons: SF Symbols standing for Android's Lucide set (ui/Icones.kt).
enum Icone {
    static let menu = "line.3.horizontal"
    static let retour = "chevron.left"
    static let plus = "plus"
    static let chercher = "magnifyingglass"
    static let fermer = "xmark"
    static let crayon = "pencil"
    static let carnet = "book.closed"
    static let taches = "checklist"
    static let somme = "sum"
    static let ciseaux = "scissors"
    static let dossier = "folder"
    static let diese = "number"
    static let epingle = "pin"
    static let desepingler = "pin.slash"
    static let corbeille = "trash"
    static let caseVide = "square"
    static let caseCochee = "checkmark.square"
    static let calendrier = "calendar.badge.clock"
    static let photos = "photo.on.rectangle"
    static let ajouterImage = "photo.badge.plus"
    static let horloge = "clock"
    static let reglages = "gearshape"
    static let copier = "doc.on.doc"
    static let oeil = "eye"
    static let oeilBarre = "eye.slash"
    static let synchro = "arrow.triangle.2.circlepath"
    static let exporter = "square.and.arrow.up"
    static let importer = "square.and.arrow.down"
    static let coche = "checkmark"
    static let auBas = "arrow.down.to.line"
    static let refaire = "arrow.counterclockwise"
    static let glisser = "arrow.left.and.right"
    static let versDroite = "arrow.right"
    static let versGauche = "arrow.left"
    static let boucles = "circle.dashed"
    static let sablier = "hourglass"
    static let promesse = "arrow.uturn.forward"
    static let question = "questionmark.bubble"
    static let langues = "globe"
    static let info = "info.circle"
    static let serveur = "server.rack"
    static let theme = "circle.lefthalf.filled"
}

/// A card (the desktop's `verre()`): a flat fill, rounded corners.
struct Carte: ViewModifier {
    var r: CGFloat
    var fond: Color
    func body(content: Content) -> some View {
        content.background(fond, in: Forme(r: r))
            .overlay { if let b = P.bordCarte { Forme(r: r).stroke(b, lineWidth: 1) } }
    }
}

extension View {
    func carte(_ r: CGFloat, _ fond: Color? = nil) -> some View { modifier(Carte(r: r, fond: fond ?? P.surface)) }

    /// A pill field (44 pt) on the screen's background.
    func champRond() -> some View {
        frame(minHeight: 44).background(P.surface, in: Pilule())
            .overlay { if let b = P.bordCarte { Pilule().stroke(b, lineWidth: 1) } }
    }

    /// A pill field on a raised surface: lighter, with a border.
    func champSurface() -> some View {
        frame(minHeight: 44)
            .background(P.fondChampSurface, in: Pilule())
            .overlay(Pilule().stroke(P.bordChampSurface, lineWidth: 1))
    }
}
