import SwiftUI

/// A quick note: a small card, opened by the + widget or the icon's menu.
/// Only « Annuler » throws the text away: leaving any other way keeps it.
struct NoteRapide: View {
    @State private var texte = ""
    @State private var garder = true
    @FocusState private var actif: Bool
    @Environment(\.dismiss) private var fermer
    @Environment(\.scenePhase) private var phase

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(t("Note rapide")).font(P.police(17, weight: .bold)).foregroundStyle(P.texteFort)
            ZStack(alignment: .topLeading) {
                if texte.isEmpty {
                    Text(t("Écris… #hashtag pour classer, - pour une liste")).foregroundStyle(P.textePale).padding(.top, 8).padding(.leading, 5)
                }
                TextEditor(text: $texte).focused($actif).scrollContentBackground(.hidden).foregroundStyle(P.texteFort).tint(P.accent)
                    .accessibilityIdentifier("noteRapide")
            }
            .font(P.police(16))
            HStack(spacing: 8) {
                Spacer()
                Bouton(libelle: t("Annuler")) { garder = false; fermer() }
                Bouton(libelle: t("Enregistrer"), primaire: true) { fermer() }
            }
        }
        .padding(18)
        .background(P.surface.ignoresSafeArea())
        .presentationDetents([.height(300)])
        .presentationBackground(P.surface)
        .onAppear { actif = true }
        .onDisappear(perform: enregistrer)
        .onChange(of: phase) { _, p in
            // Left for another app: kept at once (iOS may close this one).
            if p == .background { enregistrer(); fermer() }
        }
    }

    private func enregistrer() {
        if garder && !texte.estBlanc { Depot.shared.noteRapide(texte) }
        texte = ""
    }
}
