import SwiftUI
import UniformTypeIdentifiers

/// A group of settings (Jasette's `Groupe`): a card of radius 16.
struct Groupe<Contenu: View>: View {
    @ViewBuilder var contenu: () -> Contenu
    var body: some View {
        VStack(alignment: .leading, spacing: 0) { contenu() }.frame(maxWidth: .infinity, alignment: .leading).carte(16)
    }
}

/// A selectable row (Jasette's `ChoixRangee`): icon, title, detail, check mark if active.
struct ChoixRangee: View {
    let icone: String
    let titre: String
    let detail: String
    let actif: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 14) {
                Image(systemName: icone).font(P.police(19)).foregroundStyle(actif ? P.accent : P.textePale).frame(width: 24)
                VStack(alignment: .leading, spacing: 2) {
                    Text(titre).font(P.police(15, weight: .semibold)).foregroundStyle(P.texteFort)
                    if !detail.isEmpty { Text(detail).font(P.police(13)).foregroundStyle(P.textePale) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if actif { Image(systemName: Icone.coche).font(P.police(17, weight: .semibold)).foregroundStyle(P.accent) }
            }
            .padding(.horizontal, 16).padding(.vertical, 13)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

struct Filet: View {
    var body: some View { Rectangle().fill(P.traitFin).frame(height: 1).padding(.leading, 54) }
}

private struct TitreGroupe: View {
    let texte: String
    var body: some View {
        Text(texte).font(P.police(13, weight: .semibold)).foregroundStyle(P.textePale)
            .padding(.leading, 6).padding(.top, 18).padding(.bottom, 6)
    }
}

private struct Remarque: View {
    let texte: String
    var body: some View {
        Text(texte).font(P.police(13)).foregroundStyle(P.textePale)
            .padding(.horizontal, 16).padding(.vertical, 6)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// A .zip to save (Settings › Export).
struct DocumentZip: FileDocument {
    static var readableContentTypes: [UTType] { [.zip] }
    var donnees: Data
    init(_ d: Data) { donnees = d }
    init(configuration: ReadConfiguration) throws { donnees = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: donnees) }
}

struct EcranReglages: View {
    @AppStorage("share_name") private var nomPartage = ""
    @State private var depot = Depot.shared
    @State private var langue = Langue.shared
    @State private var apparence = Apparence.shared
    @State private var adresse = ""
    @State private var code = ""
    @State private var tic = 0
    @State private var exporte: DocumentZip?
    @State private var exporter = false
    @State private var importer = false
    @State private var nbExportees = 0

    var body: some View {
        let _ = depot.version
        let _ = tic
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                // ---- language
                TitreGroupe(texte: fe("Nom de partage", "Sharing name"))
                Groupe { ChampTexte(texte: Binding(get: { nomPartage }, set: { Partages.nommer(String($0.prefix(40))) }), indication: fe("Ton nom", "Your name")) }
                TitreGroupe(texte: t("Langue"))
                Groupe {
                    ChoixRangee(icone: Icone.langues, titre: t("Automatique"), detail: t("La langue du téléphone"), actif: langue.choix == "auto") { langue.choisir("auto") }
                    Filet()
                    ChoixRangee(icone: Icone.langues, titre: "Français", detail: "", actif: langue.choix == "fr") { langue.choisir("fr") }
                    Filet()
                    ChoixRangee(icone: Icone.langues, titre: "English", detail: "", actif: langue.choix == "en") { langue.choisir("en") }
                }

                // ---- theme (Jasette's: dark, light, EGA)
                TitreGroupe(texte: t("Thème"))
                Groupe {
                    ChoixRangee(icone: Icone.theme, titre: t("Sombre"), detail: "", actif: apparence.theme == .sombre) { apparence.choisir(.sombre) }
                    Filet()
                    ChoixRangee(icone: Icone.theme, titre: t("Clair"), detail: "", actif: apparence.theme == .clair) { apparence.choisir(.clair) }
                    Filet()
                    ChoixRangee(icone: Icone.theme, titre: "EGA", detail: "", actif: apparence.theme == .ega) { apparence.choisir(.ega) }
                }

                // ---- text size
                TitreGroupe(texte: t("Taille du texte"))
                Groupe { ChoixTaille() }

                // ---- tasks: a box, or sliding the row
                TitreGroupe(texte: t("Tâches"))
                Groupe { ChoixGesteTaches() }

                // ---- sync
                TitreGroupe(texte: t("Synchro entre appareils"))
                Groupe { synchro }

                // ---- data
                TitreGroupe(texte: t("Données"))
                Groupe {
                    Remarque(texte: t("Tout est sur cet appareil. Exporte une copie complète (notes, corbeille, photos) en .zip; « Importer » la relit sans doublons, aussi celle du Calepin de l'ordinateur."))
                    ChoixRangee(icone: Icone.exporter, titre: t("Exporter tout…"), detail: "calepin-export.json + images/", actif: false) {
                        do {
                            let (d, n) = try Echange.exporter(depot.m)
                            nbExportees = n
                            exporte = DocumentZip(d)
                            exporter = true
                        } catch {
                            depot.annoncer(error.localizedDescription)
                        }
                    }
                    Filet()
                    ChoixRangee(icone: Icone.importer, titre: t("Importer…"), detail: t("Un .zip exporté par Calepin"), actif: false) { importer = true }
                }

                // ---- app icon, as in Jasette
                TitreGroupe(texte: t("Icône de l'app"))
                Groupe { ChoixIcone() }

                // ---- about
                TitreGroupe(texte: t("À propos"))
                Groupe {
                    ChoixRangee(icone: Icone.info, titre: "Calepin \(version)", detail: t("Par Jonathan Guernon"), actif: false) {}
                }
                // The page goes on behind the bottom bar: room to read its end above it.
                Spacer().frame(height: BarreScore.hauteur + 40)
            }
            .padding(.horizontal, 16)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(P.fil)
        .task {
            adresse = Synchro.pairsManuels(depot.m).first ?? ""
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                tic += 1
            }
        }
        .fileExporter(isPresented: $exporter, document: exporte, contentType: .zip, defaultFilename: "calepin-\(Jour.aujourdhui).zip") { r in
            switch r {
            case .success: depot.annoncer(fe("\(nbExportees) note(s) exportée(s)", "\(nbExportees) note(s) exported"))
            case .failure(let e): depot.annoncer(e.localizedDescription)
            }
            exporte = nil
        }
        .fileImporter(isPresented: $importer, allowedContentTypes: [.zip, .data]) { r in
            do {
                let url = try r.get()
                let acces = url.startAccessingSecurityScopedResource()
                defer { if acces { url.stopAccessingSecurityScopedResource() } }
                let (a, s) = try Echange.importer(depot.m, try Data(contentsOf: url))
                depot.recharger()
                depot.annoncer(fe("\(a) note(s) importée(s), \(s) déjà à jour", "\(a) note(s) imported, \(s) already up to date"))
            } catch {
                depot.annoncer(error.localizedDescription)
            }
        }
    }

    private var version: String {
        let i = Bundle.main.infoDictionary
        return "\(i?["CFBundleShortVersionString"] as? String ?? "?") (\(i?["CFBundleVersion"] as? String ?? "?"))"
    }

    @ViewBuilder private var synchro: some View {
        Remarque(texte: t("Tes notes restent chez toi, chiffrées de bout en bout. Sur le serveur Calepin (un ordinateur toujours allumé), clique « Jumeler un appareil », puis écris ici son adresse et le code affiché."))
        if Synchro.coffre(depot.m) != nil {
            let serveur = Synchro.pairsManuels(depot.m).joined(separator: ", ")
            HStack(spacing: 10) {
                Image(systemName: Icone.serveur).font(P.police(16)).foregroundStyle(P.succes)
                Text(serveur.isEmpty ? t("Pas encore jumelé à un serveur.") : fe("Jumelé au serveur \(serveur)", "Paired with the server \(serveur)"))
                    .font(P.police(14, weight: .semibold)).foregroundStyle(P.texteFort)
            }
            .padding(.horizontal, 16).padding(.vertical, 6)
            let st = etatLong()
            if !st.isEmpty { Remarque(texte: st) }
            HStack(spacing: 8) {
                Bouton(libelle: t("Synchroniser"), primaire: true) {
                    Synchroniseur.shared.maintenant()
                    depot.annoncer(t("Synchro lancée"))
                }
                Bouton(libelle: t("Se déjumeler"), couleurTexte: P.danger) { depot.dejumeler() }
            }
            .padding(.horizontal, 16).padding(.vertical, 8)
        } else {
            ChampTexte(texte: $adresse, indication: t("ex. : mon-serveur.tail1234.ts.net"), clavier: .URL)
                .padding(.horizontal, 16).padding(.vertical, 6)
            HStack(spacing: 8) {
                ChampTexte(texte: $code, indication: t("Code à 6 chiffres"), clavier: .numberPad)
                Bouton(libelle: t("Jumeler"), primaire: true) {
                    depot.jumeler(adresse, code) { code = "" }
                }
            }
            .padding(.horizontal, 16).padding(.vertical, 6)
        }
        Spacer().frame(height: 8)
    }

    /// The desktop's full sync line (« Synchro 14:02 · 1/1 appareil(s) »).
    private func etatLong() -> String {
        let st = Synchroniseur.shared.etat
        let p = st.split(separator: " ", maxSplits: 3).map(String.init)
        switch p.first {
        case "ok":
            let h = p.count > 3 ? p[3] : "", a = p.count > 1 ? p[1] : "0", b = p.count > 2 ? p[2] : "0"
            return fe("Synchro \(h) · \(a)/\(b) appareil(s)", "Synced \(h) · \(a)/\(b) device(s)")
        case "err": return fe("Synchro : ", "Sync: ") + String(st.dropFirst(4))
        case "searching": return t("Synchro : cherche tes appareils…")
        default: return ""
        }
    }
}

/// The app icon, dark or white (iOS alternate icons; Android's two launchers).
struct ChoixIcone: View {
    @State private var blanche = UIApplication.shared.alternateIconName == "AppIconBlanche"

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 16) {
                ForEach([(false, t("Sombre"), "ApercuSombre"), (true, t("Blanche"), "ApercuBlanche")], id: \.0) { valeur, nom, image in
                    let choisie = blanche == valeur
                    Button {
                        guard UIApplication.shared.supportsAlternateIcons else { return }
                        UIApplication.shared.setAlternateIconName(valeur ? "AppIconBlanche" : nil) { erreur in
                            if erreur == nil { blanche = valeur; Widgets.rafraichir() }
                        }
                    } label: {
                        VStack(spacing: 6) {
                            Image(image).resizable().frame(width: 64, height: 64)
                                .clipShape(Forme(r: 14))
                            Text(nom).font(P.police(13)).foregroundStyle(choisie ? P.texteFort : P.texte)
                        }
                        .padding(12)
                        .background(choisie ? P.accent.opacity(0.18) : .clear, in: Forme(r: 16))
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 16).padding(.vertical, 10)
            Remarque(texte: t("L'icône change tout de suite; iOS affiche une petite confirmation."))
        }
    }
}
