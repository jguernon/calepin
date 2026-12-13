import SwiftUI

/// One open loop, with its note and maybe a later note that answers it (the desktop's `LoopItem`).
struct ElementBoucle: Identifiable {
    let note: Note
    let boucle: Analyse.Boucle
    let reponse: Note?
    var id: String { "\(note.id):\(boucle.ligne)" }
}

/// The open loops of the notes (the desktop's `loops::collect`).
enum Boucles {
    /// « Récentes »: loops in notes changed in the last 45 days.
    static var limite: Int64 { Int64(Date().timeIntervalSince1970 * 1000) - 45 * 86_400_000 }

    static func toutes(_ notes: [Note]) -> [ElementBoucle] {
        let recent = limite
        return notes.flatMap { n in
            Analyse.boucles(n.body).map { b in
                let rep = n.modified < recent ? nil : notes.first { o in
                    o.id != n.id && o.modified > n.created && o.modified >= recent && Analyse.repondABoucle(b, o.title + "\n" + o.body)
                }
                return ElementBoucle(note: n, boucle: b, reponse: rep)
            }
        }
        .sorted { $0.note.modified != $1.note.modified ? $0.note.modified > $1.note.modified : $0.boucle.ligne < $1.boucle.ligne }
    }

    static func recentes(_ notes: [Note]) -> [Analyse.Boucle] {
        let recent = limite
        return notes.filter { $0.modified >= recent }.flatMap { Analyse.boucles($0.body) }
    }
}

/// « Boucles ouvertes »: what the notes promise, await or ask, not settled yet.
struct EcranBoucles: View {
    @State private var depot = Depot.shared
    @State private var toutes = false

    var body: some View {
        let elements = Boucles.toutes(depot.notes)
        let montres = toutes ? elements : elements.filter { $0.note.modified >= Boucles.limite }
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                ForEach([(false, t("Récentes")), (true, t("Toutes"))], id: \.1) { v, nom in
                    Button { toutes = v } label: {
                        Text(nom).font(.system(size: 14)).foregroundStyle(toutes == v ? P.texteFort : P.texte)
                            .padding(.horizontal, 14).padding(.vertical, 7)
                            .background(toutes == v ? P.choisi : P.surface, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
            }
            Text(t("Ce que tes notes promettent, attendent ou demandent, pas encore réglé. « Réglé » ajoute ✓ au bout de la ligne."))
                .font(.system(size: 13)).foregroundStyle(P.textePale)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 8) {
                    if montres.isEmpty {
                        Text(toutes ? t("Aucune boucle ouverte. Tout est réglé!") : t("Aucune boucle ouverte ces 45 derniers jours."))
                            .font(.system(size: 15)).foregroundStyle(P.textePale).padding(8)
                    }
                    ForEach(montres) { e in RangeeBoucle(e: e) }
                    Spacer().frame(height: 150)
                }
            }
        }
        .padding(.horizontal, 14).padding(.top, 14)
    }
}

private struct RangeeBoucle: View {
    let e: ElementBoucle

    var body: some View {
        let (ic, genre): (String, String) = {
            switch e.boucle.genre {
            case .promesse: return (Icone.promesse, t("Promis"))
            case .attente: return (Icone.sablier, t("En attente"))
            case .question: return (Icone.question, t("Question"))
            }
        }()
        let date = Date(timeIntervalSince1970: TimeInterval(e.note.modified) / 1000)
        let f = DateFormatter()
        let _ = f.dateFormat = "yyyy-MM-dd"
        let titre = e.note.titreAffiche.isEmpty ? t("Nouvelle note") : e.note.titreAffiche
        let meta = [genre, e.boucle.personne, titre, f.string(from: date)].compactMap { $0 }.joined(separator: " · ")
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: ic).font(.system(size: 15)).foregroundStyle(P.tag).frame(width: 20).padding(.top, 2)
            VStack(alignment: .leading, spacing: 4) {
                Text(e.boucle.texte).font(.system(size: 15)).foregroundStyle(P.texteFort).fixedSize(horizontal: false, vertical: true)
                Text(meta).font(.system(size: 12)).foregroundStyle(P.textePale).lineLimit(1)
                if let r = e.reponse {
                    let rt = r.titreAffiche.isEmpty ? t("Nouvelle note") : r.titreAffiche
                    Button { Depot.shared.ouvrir(r.id) } label: {
                        Text(fe("Peut-être réglé dans « \(rt) »", "Maybe settled in “\(rt)”")).font(.system(size: 13)).foregroundStyle(P.accent)
                    }
                    .buttonStyle(.plain)
                    .padding(.top, 2)
                    Bouton(libelle: t("Oui, fermer"), primaire: true) { Depot.shared.fermerBoucle(e.note.id, e.boucle.ligne) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Button { Depot.shared.fermerBoucle(e.note.id, e.boucle.ligne) } label: {
                HStack(spacing: 4) {
                    Image(systemName: Icone.coche).font(.system(size: 12, weight: .semibold)).foregroundStyle(P.succes)
                    Text(t("Réglé")).font(.system(size: 13)).foregroundStyle(P.texte)
                }
                .padding(.horizontal, 10).padding(.vertical, 6)
                .background(P.fil, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 12).padding(.vertical, 11)
        .background(P.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .contentShape(Rectangle())
        .onTapGesture { Depot.shared.ouvrir(e.note.id) }
    }
}
