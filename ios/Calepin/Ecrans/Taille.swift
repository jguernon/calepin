import SwiftUI

/// The size of the text in a note (the desktop's src/ui/zoom.rs): one to start
/// from (« Réglages »), and one of its own for each note zoomed with two
/// fingers. Both stay on this device: nothing is synced, zooming is not editing.
@Observable
final class TailleTexte {
    static let shared = TailleTexte()
    static let normale = 16, min = 12, max = 40
    private static let cle = "taille"

    private(set) var depart: Int

    init() { depart = Self.lire(UserDefaults.standard.string(forKey: Self.cle)) ?? Self.normale }

    func choisirDepart(_ taille: Int) {
        depart = Self.borner(taille)
        UserDefaults.standard.set(String(depart), forKey: Self.cle)
    }

    /// How much larger than usual the tasks are drawn: the settings' size only, never a note's own zoom.
    var echelle: CGFloat { CGFloat(depart) / CGFloat(Self.normale) }

    static func borner(_ t: Int) -> Int { Swift.min(Swift.max(t, min), max) }
    static func lire(_ v: String?) -> Int? { v.flatMap(Int.init).map(borner) }

    /// The height of a line (25 at 16, the desktop's).
    static func ligne(_ taille: Int) -> CGFloat { (CGFloat(taille) * 25 / 16).rounded() }

    static func cleNote(_ id: String) -> String { "taille:\(id)" }

    /// A note's size: its own, or the one from the settings.
    func de(_ id: String, _ m: Magasin) -> Int { Self.lire(m.meta(Self.cleNote(id))) ?? depart }

    /// Back at the starting size, the note follows the settings again.
    func garder(_ id: String, _ taille: Int, _ m: Magasin) { m.ecrireMeta(Self.cleNote(id), taille == depart ? "" : String(taille)) }
}

/// The settings' part: the starting size, with a sample line and a task as they will be.
struct ChoixTaille: View {
    @State private var taille = TailleTexte.shared

    var body: some View {
        let n = taille.depart
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Bouton(libelle: "A−") { taille.choisirDepart(n - 1) }.accessibilityLabel(t("Texte plus petit"))
                Text("\(n)").font(P.police(16, weight: .semibold)).foregroundStyle(P.texteFort).frame(minWidth: 32)
                Bouton(libelle: "A+") { taille.choisirDepart(n + 1) }.accessibilityLabel(t("Texte plus gros"))
                if n != TailleTexte.normale { Bouton(libelle: t("Normale")) { taille.choisirDepart(TailleTexte.normale) } }
            }
            Text(fe("Acheter du pain, appeler Julie demain.", "Buy bread, call Julie tomorrow.")).font(P.police(CGFloat(n))).foregroundStyle(P.texte)
            if let x = Analyse.taches(fe("- [ ] Appeler Julie", "- [ ] Call Julie")).first { RangeeTache(tache: x, auBas: {}) {} }
            Text(t("Dans une note, écarte ou rapproche deux doigts : elle garde sa propre taille.")).font(P.police(13)).foregroundStyle(P.textePale)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.horizontal, 16).padding(.vertical, 12)
    }
}
