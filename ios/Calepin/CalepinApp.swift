import SwiftUI

@main
struct CalepinApp: App {
    @Environment(\.scenePhase) private var phase
    @UIApplicationDelegateAdaptor(Delegue.self) private var delegue

    init() {
        Depot.shared.demarrer()
        #if DEBUG
        Essai.appliquer()
        #endif
    }

    var body: some Scene {
        WindowGroup {
            Racine().onOpenURL { Depot.shared.suivre($0) }
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                    if let url = activity.webpageURL { Depot.shared.suivre(url) }
                }
        }
        .onChange(of: phase) { _, p in
            switch p {
            case .active:
                // Back in front: what the widgets settled, then pull from the server now.
                Depot.shared.appliquerWidgets()
                Synchroniseur.shared.maintenant()
            case .background: Widgets.ecrire()
            default: break
            }
        }
    }
}

/// The icon's menu (« Note rapide »): SwiftUI only hands it to a scene delegate.
final class Delegue: NSObject, UIApplicationDelegate {
    func application(_ app: UIApplication, configurationForConnecting s: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        if let r = options.shortcutItem { Self.suivre(r) }
        let c = UISceneConfiguration(name: nil, sessionRole: s.role)
        c.delegateClass = DelegueScene.self
        return c
    }

    @MainActor
    static func suivre(_ r: UIApplicationShortcutItem) {
        if let u = URL(string: "calepin://\(r.type)") { Depot.shared.suivre(u) }
    }
}

final class DelegueScene: NSObject, UIWindowSceneDelegate {
    func windowScene(_ s: UIWindowScene, performActionFor r: UIApplicationShortcutItem, completionHandler fait: @escaping (Bool) -> Void) {
        Delegue.suivre(r)
        fait(true)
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
            // The widgets wear the app's theme and language.
            .onChange(of: apparence.theme) { _, _ in Widgets.rafraichir() }
            .onChange(of: Langue.shared.choix) { _, _ in Widgets.rafraichir() }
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
        case "temps": depot.horloge = true
        case "photos": depot.vue = .photos
        case "corbeille": depot.vue = .corbeille
        case "reglages": depot.vue = .reglages
        default: break
        }
        if let titre = d.string(forKey: "essaiNote"), let n = depot.notes.first(where: { $0.title == titre }) {
            depot.ouvrir(n.id)
        }
        // -essaiNouvelle "<text>": a note made now with that text (¶: a new line), opened (the screen tests).
        if let texte = d.string(forKey: "essaiNouvelle") {
            let n = Note.nouvelle("Essai", texte.replacingOccurrences(of: "¶", with: "\n"))
            depot.m.enregistrer(n)
            if d.bool(forKey: "essaiAssistant") {
                let a = AnalyseAssistant(id: n.id, fingerprint: AnalyseAssistant.empreinte(n), updated: 1,
                    points: [Suggestion(texte: "Appeler la clinique", genre: "suivi", echeance: ""),
                             Suggestion(texte: "Réserver une salle", genre: "a_faire", echeance: "")])
                let page = PageAssistant(kind: "assistant", device: "essai", since: 0, cursor: 1, items: [a])
                _ = try? depot.m.recevoirAnalyses(page, "essaiAssistantCurseur")
            }
            depot.recharger()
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
