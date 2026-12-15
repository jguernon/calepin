import SwiftUI
import UIKit

/// How tasks are checked (the desktop's src/ui/swipe.rs): a box, or sliding the
/// row, one way to mark it done, the other way to send it to the bottom of its
/// list. Kept on this device.
@Observable
final class GesteTaches {
    static let shared = GesteTaches()
    private static let cleStyle = "taches_style", cleSens = "taches_sens"

    private(set) var glisser: Bool
    /// « Fait » is to the left (else to the right).
    private(set) var faitAGauche: Bool

    init() {
        let d = UserDefaults.standard
        glisser = d.string(forKey: Self.cleStyle) == "glisser"
        faitAGauche = d.string(forKey: Self.cleSens) == "gauche"
    }

    func choisirStyle(_ g: Bool) {
        glisser = g
        UserDefaults.standard.set(g ? "glisser" : "case", forKey: Self.cleStyle)
    }

    func choisirSens(_ gauche: Bool) {
        faitAGauche = gauche
        UserDefaults.standard.set(gauche ? "gauche" : "droite", forKey: Self.cleSens)
    }

    /// Sliding by `dx` means « done » (else « to the bottom »).
    func estFait(_ dx: CGFloat) -> Bool { (dx < 0) == faitAGauche }
}

/// At the left of a task: its box or, for tasks that slide, a dot, then a check.
struct MarqueTache: View {
    let faite: Bool
    var taille: CGFloat = 18

    var body: some View {
        let glisser = GesteTaches.shared.glisser
        if glisser && !faite {
            Rond().fill(P.icone).frame(width: taille * 0.38, height: taille * 0.38).frame(width: taille * 1.15, height: taille * 1.15)
        } else {
            Image(systemName: glisser ? Icone.coche : faite ? Icone.caseCochee : Icone.caseVide).font(P.police(taille))
                .foregroundStyle(faite ? P.succes : P.icone)
        }
    }
}

/// A task row that slides when the settings say so. `auBas` nil: its list has no
/// bottom to go to (sorted by date), that side doesn't move. `toucher`: a tap on
/// the row, when it slides.
struct TacheGlissante<Contenu: View>: View {
    let faite: Bool
    let basculer: () -> Void
    let auBas: (() -> Void)?
    var toucher: () -> Void = {}
    @ViewBuilder var contenu: () -> Contenu
    @State private var geste = GesteTaches.shared
    @State private var dx: CGFloat = 0

    /// Let go past this, the slide counts.
    private static var compte: CGFloat { 80 }
    private static var maximum: CGFloat { 140 }

    var body: some View {
        if geste.glisser {
            contenu()
                .background(dx == 0 ? .clear : (P.ega ? P.choisi : P.surface), in: Forme(r: 8))
                .offset(x: dx)
                .background { if dx != 0 { dessous } }
                .clipShape(Forme(r: 8))
                .overlay { SurfaceGlisse(bouge: bouger, lache: lacher, toucher: toucher).accessibilityHidden(true) }
                .accessibilityElement(children: .combine)
                .accessibilityAction(named: t(faite ? "À faire" : "Fait"), basculer)
                .accessibilityAction(named: t("Au bas")) { auBas?() }
        } else {
            contenu()
        }
    }

    private func suivi(_ x: CGFloat) -> CGFloat {
        !geste.estFait(x) && auBas == nil ? 0 : min(max(x, -Self.maximum), Self.maximum)
    }

    private func bouger(_ x: CGFloat) {
        let avant = abs(dx) >= Self.compte
        dx = suivi(x)
        if !avant && abs(dx) >= Self.compte { UIImpactFeedbackGenerator(style: .medium).impactOccurred() }
    }

    private func lacher(_ x: CGFloat) {
        let fin = suivi(x)
        withAnimation(.spring(response: 0.3, dampingFraction: 0.8)) { dx = 0 }
        guard abs(fin) >= Self.compte else { return }
        if geste.estFait(fin) { basculer() } else { auBas?() }
    }

    /// What shows where the row was: full color once letting go counts.
    private var dessous: some View {
        let compte = abs(dx) >= Self.compte
        let (icone, nom, couleur): (String, String, Color) = !geste.estFait(dx) ? (Icone.auBas, t("Au bas"), P.accent)
            : faite ? (Icone.refaire, t("À faire"), P.averti) : (Icone.coche, t("Fait"), P.succes)
        return HStack(spacing: 6) {
            Image(systemName: icone).font(P.police(15, weight: .semibold))
            Text(nom).font(P.police(14, weight: .semibold)).lineLimit(1)
        }
        .foregroundStyle(compte ? (P.ega ? Color.black : .white) : couleur)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: dx < 0 ? .trailing : .leading)
        .background(compte ? couleur : couleur.opacity(0.18), in: Forme(r: 8))
    }
}

/// The finger on a sliding row: a pan that starts sideways only, so the list
/// keeps scrolling up and down (SwiftUI's DragGesture would hold it back).
private struct SurfaceGlisse: UIViewRepresentable {
    let bouge: (CGFloat) -> Void
    let lache: (CGFloat) -> Void
    let toucher: () -> Void

    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        let pan = UIPanGestureRecognizer(target: context.coordinator, action: #selector(Coordinateur.glisser(_:)))
        pan.delegate = context.coordinator
        pan.maximumNumberOfTouches = 1
        v.addGestureRecognizer(pan)
        v.addGestureRecognizer(UITapGestureRecognizer(target: context.coordinator, action: #selector(Coordinateur.toucher)))
        return v
    }

    func updateUIView(_ v: UIView, context: Context) { context.coordinator.s = self }
    func makeCoordinator() -> Coordinateur { Coordinateur(self) }

    final class Coordinateur: NSObject, UIGestureRecognizerDelegate {
        var s: SurfaceGlisse
        init(_ s: SurfaceGlisse) { self.s = s }

        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard let pan = g as? UIPanGestureRecognizer else { return true }
            let v = pan.velocity(in: pan.view)
            return abs(v.x) > abs(v.y)
        }

        @objc func glisser(_ g: UIPanGestureRecognizer) {
            let x = g.translation(in: g.view).x
            switch g.state {
            case .began, .changed: s.bouge(x)
            case .ended: s.lache(x)
            case .cancelled, .failed: s.lache(0)
            default: break
            }
        }

        @objc func toucher() { s.toucher() }
    }
}

/// The settings' part: box or slide, which way, and tasks to try it on.
struct ChoixGesteTaches: View {
    @State private var geste = GesteTaches.shared
    @State private var essai = fe("- [ ] Appeler Julie\n- [ ] Acheter du pain\n- [ ] Arroser les plantes",
                                  "- [ ] Call Julie\n- [ ] Buy bread\n- [ ] Water the plants")

    var body: some View {
        ChoixRangee(icone: Icone.caseCochee, titre: t("Case à cocher"), detail: t("Toucher la tâche pour la cocher"), actif: !geste.glisser) { geste.choisirStyle(false) }
        Filet()
        ChoixRangee(icone: Icone.glisser, titre: t("Glisser la tâche"), detail: t("D'un côté : faite. De l'autre : au bas de sa liste"), actif: geste.glisser) { geste.choisirStyle(true) }
        if geste.glisser {
            Filet()
            ChoixRangee(icone: Icone.versDroite, titre: t("Fait à droite"), detail: t("Au bas à gauche"), actif: !geste.faitAGauche) { geste.choisirSens(false) }
            Filet()
            ChoixRangee(icone: Icone.versGauche, titre: t("Fait à gauche"), detail: t("Au bas à droite"), actif: geste.faitAGauche) { geste.choisirSens(true) }
        }
        Filet()
        VStack(alignment: .leading, spacing: 2) {
            Text(t("Essaie ici :")).font(P.police(13)).foregroundStyle(P.textePale).padding(.leading, 8).padding(.bottom, 2)
            ForEach(Analyse.taches(essai), id: \.self) { x in
                RangeeTache(tache: x, auBas: { essai = Analyse.tacheAuBas(essai, x.ligne) }) { essai = Analyse.basculer(essai, x.ligne) }
            }
        }
        .padding(8)
    }
}
