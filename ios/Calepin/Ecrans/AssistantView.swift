import SwiftUI

struct RaccourciAssistant: View {
    let note: Note
    let edition: Edition
    @Binding var ouvert: Bool
    @State private var analyse: AnalyseAssistant?
    @State private var marques: [String: String] = [:]
    private let depot = Depot.shared

    private var titre: String { fe("À retenir", "Worth remembering") }

    private func charger() {
        analyse = depot.m.analyse(note.id)
        var etats = [String: String]()
        for p in analyse?.suggestions(note) ?? [] {
            etats[p.id] = depot.m.meta(p.cle(note.id))
        }
        marques = etats
    }

    private func marquer(_ p: Suggestion, _ etat: String) {
        depot.m.ecrireMeta(p.cle(note.id), etat)
        marques[p.id] = etat
    }

    var body: some View {
        let aJour = edition.titre == note.title && edition.corps == note.body
        let points = aJour ? analyse?.suggestions(note) ?? [] : []
        TimelineView(.periodic(from: .now, by: 30)) { instant in
            let maintenant = Int64(instant.date.timeIntervalSince1970 * 1000)
            let visibles = points.filter { Suggestion.visible(marques[$0.id], maintenant) }
            ZStack {
                if !visibles.isEmpty {
                    IconeBouton(icone: "sparkles", description: titre, teinte: P.accent, taille: 21) { ouvert = true }
                        .accessibilityIdentifier("assistant-raccourci")
                        .accessibilityValue(String(visibles.count))
                }
            }
            .sheet(isPresented: $ouvert) {
                panneau(visibles, disponible: aJour && analyse != nil)
                    .presentationDetents([.medium, .large])
                    .presentationDragIndicator(.visible)
            }
        }
        .onChange(of: depot.version, initial: true) { _, _ in charger() }
    }

    private func libelle(_ genre: String) -> String {
        switch genre {
        case "rendez_vous": return fe("Rendez-vous", "Appointment")
        case "suivi": return fe("Suivi", "Follow-up")
        case "a_faire": return fe("À faire", "To do")
        default: return titre
        }
    }

    private func panneau(_ points: [Suggestion], disponible: Bool) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Image(systemName: "sparkles").foregroundStyle(P.accent)
                Text(titre).font(P.police(20, weight: .bold)).foregroundStyle(P.texteFort)
                Spacer()
                Button(t("Fermer")) { ouvert = false }.foregroundStyle(P.accent)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if points.isEmpty {
                        Text(disponible ? fe("Rien à afficher pour le moment.", "Nothing to show right now.") :
                            fe("Ouvre cette note sur ton ordinateur avec l’assistant activé, puis synchronise les deux appareils.",
                               "Open this note on your computer with the assistant enabled, then sync both devices."))
                            .foregroundStyle(P.texte).font(P.police(16))
                        if !disponible {
                            Bouton(libelle: fe("Synchroniser", "Sync"), primaire: true) { Synchroniseur.shared.maintenant() }
                        }
                    }
                    ForEach(points) { point in
                        VStack(alignment: .leading, spacing: 8) {
                            Text(libelle(point.genre)).font(P.police(13, weight: .semibold)).foregroundStyle(P.accent)
                            Text(point.texte).font(P.police(16)).foregroundStyle(P.texteFort)
                            if !point.echeance.isEmpty { PuceEcheance(due: point.echeance) }
                            HStack {
                                Bouton(libelle: fe("Fait", "Done"), primaire: true) { marquer(point, "fait") }
                                Bouton(libelle: fe("Plus tard (3 h)", "Later (3 h)")) {
                                    marquer(point, "plus_tard:\(maintenantMs() + Suggestion.rappel)")
                                }
                            }
                        }
                        Divider()
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
            }
        }.padding(.horizontal, 18).padding(.top, 26).background(P.surface)
    }
}
