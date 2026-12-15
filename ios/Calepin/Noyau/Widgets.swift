import Foundation
import UIKit
import WidgetKit

/// The app's side of the home screen widgets: writes what they show at every
/// change (batched), and has them drawn again when it differs.
@MainActor
enum Widgets {
    private static var travail: Task<Void, Never>?
    private static var dernier: Partage.Etat?

    static func rafraichir() {
        travail?.cancel()
        travail = Task {
            try? await Task.sleep(nanoseconds: 400_000_000)
            if !Task.isCancelled { ecrire() }
        }
    }

    /// Right away: the app is leaving the screen.
    static func ecrire() {
        travail?.cancel()
        guard Depot.shared.m != nil else { return }
        let e = Partage.Etat(anglais: Langue.anglais, theme: Apparence.shared.theme.rawValue,
                             iconeBlanche: UIApplication.shared.alternateIconName == "AppIconBlanche",
                             taches: taches(Depot.shared.notes), boucles: boucles(Depot.shared.notes))
        if e == dernier { return }
        dernier = e
        Partage.ecrireEtat(e)
        WidgetCenter.shared.reloadAllTimelines()
    }

    /// Anyone can see a home screen: confirmed passwords hidden.
    private static func corps(_ n: Note) -> String { n.secretsYes.isEmpty ? n.body : Secrets.masquer(n.body, n.secretsYes) }

    static func taches(_ notes: [Note]) -> [Partage.Tache] {
        notes.flatMap { n in
            Analyse.taches(corps(n)).filter { !$0.faite }.map { Partage.Tache(note: n.id, titre: n.titreAffiche, ligne: $0.ligne, texte: $0.texte) }
        }
    }

    static func boucles(_ notes: [Note]) -> [Partage.Boucle] {
        let limite = Boucles.limite
        return notes.filter { $0.modified >= limite }.sorted { $0.modified > $1.modified }.flatMap { n in
            Analyse.boucles(corps(n)).map { b in
                let genre: String
                switch b.genre {
                case .promesse: genre = t("Promis")
                case .attente: genre = t("En attente")
                case .question: genre = t("Question")
                }
                let titre = n.titreAffiche.isEmpty ? t("Nouvelle note") : n.titreAffiche
                return Partage.Boucle(note: n.id, ligne: b.ligne, texte: b.texte, meta: [genre, b.personne, titre].compactMap { $0 }.joined(separator: " · "))
            }
        }
    }
}
