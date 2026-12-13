import SwiftUI

@main
struct CalepinApp: App {
    @Environment(\.scenePhase) private var phase

    init() {
        Depot.shared.demarrer()
        #if DEBUG
        Essai.appliquer()
        #endif
    }

    var body: some Scene {
        WindowGroup {
            Racine()
        }
        .onChange(of: phase) { _, p in
            // Back in front: pull from the server now.
            if p == .active { Synchroniseur.shared.maintenant() }
        }
    }
}

/// The app under the chosen theme: rebuilt whole when it changes (the
/// editor's UIKit colors and fonts are set when it is created).
struct Racine: View {
    @State private var apparence = Apparence.shared

    var body: some View {
        AppView()
            .id(apparence.theme)
            .preferredColorScheme(P.schema)
            .tint(P.accent)
    }
}

#if DEBUG
/// Debug-only launch arguments, to open a given screen in the simulator
/// (App Store screenshots: `xcrun simctl launch <sim> ca.calepin -essaiVue taches`):
/// -essaiVue notes|echeances|taches|boucles|temps|photos|corbeille|reglages,
/// -essaiNote <title>, -essaiTachesNote YES, -essaiTiroir YES,
/// -essaiGlissiere <0…1> (the timeline's scrubber held there), -langue fr|en,
/// -essaiEtat "ok 1 1 9:38" (the sync status shown, nothing is contacted),
/// -essaiJumeler "<address> <6 digits>" (pairs with a test server).
enum Essai {
    private static let d = UserDefaults.standard
    static var tachesNote: Bool { d.bool(forKey: "essaiTachesNote") }
    static var glissiere: CGFloat? { d.object(forKey: "essaiGlissiere") == nil ? nil : CGFloat(d.double(forKey: "essaiGlissiere")) }

    @MainActor
    static func appliquer() {
        let depot = Depot.shared
        switch d.string(forKey: "essaiVue") {
        case "echeances": depot.onglet = .echeances
        case "taches": depot.vue = .taches
        case "boucles": depot.vue = .boucles
        case "temps": depot.vue = .ligneDuTemps
        case "photos": depot.vue = .photos
        case "corbeille": depot.vue = .corbeille
        case "reglages": depot.vue = .reglages
        default: break
        }
        if let titre = d.string(forKey: "essaiNote"), let n = depot.notes.first(where: { $0.title == titre }) {
            depot.ouvrir(n.id)
        }
        if d.bool(forKey: "essaiTiroir") { depot.tiroir = true }
        // End-to-end test against a test server: -essaiJumeler "adresse 123456".
        if let j = d.string(forKey: "essaiJumeler")?.split(separator: " "), j.count == 2 {
            depot.jumeler(String(j[0]), String(j[1])) {}
        }
    }
}
#endif
