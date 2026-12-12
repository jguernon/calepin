import SwiftUI
import UIKit

// Jasette's « Sombre » (dark) theme: the values of Android's ui/Theme.kt
// (`P`), which are the desktop's Palette::sombre(). Dark only.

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

/// The palette under Jasette's names (`P.fond`, `P.accent`…).
/// `expediteur` (#f08a6c, a group's sender name in Jasette) is the hashtag color.
enum P {
    static let fond = Color(hex: 0x1c1c1e)
    static let barre = Color(hex: 0x1c1c1e)
    static let liste = Color(hex: 0x252527)
    static let fil = Color(hex: 0x000000)
    static let surface = Color(hex: 0x2c2c2e)
    static let champ = Color(hex: 0x333336)
    static let choisi = Color(hex: 0x3a3a3c)
    static let traitFin = Color(hex: 0x333335)
    static let menu = Color(hex: 0x2c2c2e)
    static let texteFort = Color(hex: 0xffffff)
    static let texte = Color(hex: 0xc7c7cc)
    static let textePale = Color(hex: 0x8e8e93)
    static let apercu = Color(hex: 0xa0a0a5)
    static let icone = Color(hex: 0xa0a0a5)
    static let accent = Color(hex: 0x2f6bff)
    static let expediteur = Color(hex: 0xf08a6c)
    /// Hashtags: Jasette's group sender color, as on the desktop.
    static let tag = expediteur
    static let trouve = Color(hex: 0xffd60a)
    static let danger = Color(hex: 0xff453a)
    static let succes = Color(hex: 0x30d158)
    static let averti = Color(hex: 0xd97706)
    /// A field on a raised surface (card, dialog): lighter, with a border.
    static let fondChampSurface = Color(hex: 0x3a3a3c)
    static let bordChampSurface = Color(hex: 0x4a4a4e)

    enum U {
        static let texte = UIColor(hex: 0xc7c7cc)
        static let textePale = UIColor(hex: 0x8e8e93)
        static let texteFort = UIColor.white
        static let accent = UIColor(hex: 0x2f6bff)
        static let tag = UIColor(hex: 0xf08a6c)
        static let champ = UIColor(hex: 0x333336)
        static let surface = UIColor(hex: 0x2c2c2e)
        static let icone = UIColor(hex: 0xa0a0a5)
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
    static let ligneDuTemps = "rectangle.stack"
    static let reglages = "gearshape"
    static let copier = "doc.on.doc"
    static let synchro = "arrow.triangle.2.circlepath"
    static let exporter = "square.and.arrow.up"
    static let importer = "square.and.arrow.down"
    static let coche = "checkmark"
    static let boucles = "circle.dashed"
    static let sablier = "hourglass"
    static let promesse = "arrow.uturn.forward"
    static let question = "questionmark.bubble"
    static let langues = "globe"
    static let info = "info.circle"
    static let serveur = "server.rack"
}

/// A card (the desktop's `verre()`): a flat fill, rounded corners.
struct Carte: ViewModifier {
    var r: CGFloat
    var fond: Color = P.surface
    func body(content: Content) -> some View {
        content.background(fond, in: RoundedRectangle(cornerRadius: r, style: .continuous))
    }
}

extension View {
    func carte(_ r: CGFloat, _ fond: Color = P.surface) -> some View { modifier(Carte(r: r, fond: fond)) }

    /// A pill field (44 pt) on the screen's background.
    func champRond() -> some View {
        frame(minHeight: 44).background(P.surface, in: Capsule())
    }

    /// A pill field on a raised surface: lighter, with a border.
    func champSurface() -> some View {
        frame(minHeight: 44)
            .background(P.fondChampSurface, in: Capsule())
            .overlay(Capsule().stroke(P.bordChampSurface, lineWidth: 1))
    }
}
