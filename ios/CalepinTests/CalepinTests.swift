import CryptoKit
import XCTest
@testable import Calepin

final class ConflitTests: XCTestCase {
    func testConflitSimultane() {
        var a = Note(id: "id", body: "Ｚ", created: 1, modified: 2)
        var b = a
        b.body = "😀"
        XCTAssertTrue(b.prioritaireSur(a))
        XCTAssertFalse(a.prioritaireSur(b))
        XCTAssertFalse(b.prioritaireSur(b))
        a.deleted = true
        XCTAssertTrue(a.prioritaireSur(b))
        a.deleted = false
        a.modified = 3
        XCTAssertTrue(a.prioritaireSur(b))
    }
}

/// The sync code ↔ keys derivation and the wire format must match the
/// desktop's src/sync.rs byte for byte. The reference values come from the
/// desktop's `Vault` code run on the fixed secret 01 02 … 0f
/// (`.cache/verif-rust`, the same vectors as Android's CoffreTest.kt).
final class CoffreTests: XCTestCase {
    private let secret: [UInt8] = (1...15).map { UInt8($0) }

    func testDerivationIdentiqueAuBureau() throws {
        let v = try Coffre(secret)
        XCTAssertEqual(v.code(), "0410-6105-0R3G-G28A-1C60-T3GF")
        XCTAssertEqual(v.idCoffre(), "942fed89fbcd6f59b5fb7b83a02e1ab9")
        XCTAssertEqual(v.idBalise(), "2b2d08846868f849f13fa578")
        // A blob sealed by the desktop (fixed nonce 09 × 12) opens here.
        XCTAssertEqual(String(decoding: try v.ouvrir("CQkJCQkJCQkJCQkJ1QWZ3mExpR56kH7neo0DXn0xjww="), as: UTF8.self), "allo")
        // And sealing with that nonce gives the desktop's exact bytes.
        let n = try AES.GCM.Nonce(data: Data(repeating: 9, count: 12))
        XCTAssertEqual(try v.sceller(Data("allo".utf8), nonce: n), "CQkJCQkJCQkJCQkJ1QWZ3mExpR56kH7neo0DXn0xjww=")
    }

    func testChargeUtileDuBureau() throws {
        // A note payload sealed by the desktop, read with the same serde field names.
        let blob = "BwcHBwcHBwcHBwcHEfsQFOXV+EgzEfeCPM6l54wRcQnlKT2Xf3S6VPyiy0MjKaqrTLHU6u541ejKYGfgyb9ng3JXTwJBMN8a5hoir/JYe1ew1BBY1Rws1HQ7vZKfAnMwAKrZjABQngMauxKD8xV4iYoxsWRiPQ4OD/P6AnegSOZ3RkbFbGSsiQHXqpBxKJqJvan8jjs9skecyevcKoTFb2hudyvULbB3LoNUSzcBV3gInaN5PZUy1yCeoH3IFz4G4DmeS75XS9aI/wA8elm880FAAVXW0EPkanMBLAoQnr/U4yE+ZdthWAhgLUv0mGvzezf7ZAEMbgFEkb0Iy3a3YknXcfVE4EtKxO+NmbNLzDe/ukwfcKpFOJsK"
        let c = try Coffre(secret)
        let p = try Json.objet(try c.ouvrir(blob))
        XCTAssertEqual(p["kind"] as? String, "note")
        let n = try Json.note(p["note"] as! [String: Any])
        XCTAssertEqual(n, Note(id: "n1", title: "Bonjour", body: "de A #test\n- [ ] lait", folder: "Perso", created: 1765400000000,
                               modified: 1765400000123, pinned: true, secretsYes: ["0123456789abcdef"]))
        // What we send: sealed here, printed for the desktop to open (.cache/verif-rust <blob>).
        let aller = Json.donnees(["kind": "note", "note": Json.note(n)])
        let scelle = try c.sceller(aller)
        print("BLOB_SWIFT=\(scelle)")
        XCTAssertEqual(try c.ouvrir(scelle), aller)
        // The same record through the sync path: merged into a fresh store.
        let m = try magasinEssai()
        XCTAssertTrue(Synchro.appliquer(m, c, blob))
        XCTAssertEqual(m.note("n1")?.body, "de A #test\n- [ ] lait")
        XCTAssertFalse(Synchro.appliquer(m, c, blob), "not newer: not applied twice")
        XCTAssertFalse(Synchro.appliquer(m, Coffre.generer(), blob), "a wrong vault opens nothing")
    }

    /// The desktop's `code_roundtrip_and_crypto` test, ported.
    func testCodeAllerRetourEtChiffrement() throws {
        let v = Coffre.generer()
        let code = v.code()
        let w = try Coffre.lire(code.lowercased().replacingOccurrences(of: "0", with: "o"))
        XCTAssertEqual(v.secret, w.secret)
        XCTAssertEqual(v.secret, try Coffre.lire("\(code)@old.relay").secret)
        XCTAssertEqual(v.idCoffre(), w.idCoffre())
        let blob = try v.sceller(Data("allo".utf8))
        XCTAssertEqual(String(decoding: try w.ouvrir(blob), as: UTF8.self), "allo")
        XCTAssertThrowsError(try Coffre.generer().ouvrir(blob))
        XCTAssertThrowsError(try Coffre.lire("ABC")) { XCTAssertTrue($0.localizedDescription.contains("24")) }
        XCTAssertEqual(Coffre.url("laptop.ts.net"), "http://laptop.ts.net:47910")
        XCTAssertEqual(Coffre.url("10.0.0.2:47911"), "http://10.0.0.2:47911")
    }

    /// A page of changes: sealed records in revision order, that another device opens.
    func testChangementsEtFusion() throws {
        let a = try magasinEssai(), b = try magasinEssai()
        let c = Coffre.generer()
        var n = Note.nouvelle("Bonjour", "de A #test", "Perso")
        n = a.enregistrer(n)
        let (recs, plus) = try Synchro.changements(a, c, 0)
        XCTAssertFalse(plus)
        XCTAssertEqual(recs.count, 1)
        XCTAssertEqual(Json.i64(recs[0]["rev"]), 1)
        XCTAssertTrue(Synchro.appliquer(b, c, recs[0]["blob"] as! String))
        XCTAssertEqual(b.note(n.id), a.note(n.id))
        XCTAssertEqual(try Synchro.changements(a, c, 1).0.count, 0)
    }

    private func magasinEssai() throws -> Magasin {
        let d = FileManager.default.temporaryDirectory.appendingPathComponent("calepin-essai-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: d) }
        return try Magasin(dossier: d)
    }
}

/// The desktop's src/analysis.rs tests (Android's AnalyseTest.kt), ported.
final class AnalyseTests: XCTestCase {
    func testHashtags() {
        let t = "# Titre\nVoir #projet et #Épicerie, pas #123 ni a#b ni #fff-\nhttp://x.com/#frag"
        XCTAssertEqual(Analyse.hashtags(t), ["fff", "projet", "épicerie"])
    }

    func testMots() { XCTAssertEqual(Analyse.mots("Bonjour, le monde ! — 42"), 4) }

    func testTachesEtBascule() {
        let t = "x\n- [ ] lait\n- [x] pain\n"
        XCTAssertEqual(Analyse.taches(t).count, 2)
        XCTAssertEqual(Analyse.basculer(t, 1), "x\n- [x] lait\n- [x] pain\n")
        XCTAssertEqual(Analyse.basculer(t, 2), "x\n- [ ] lait\n- [ ] pain\n")
        XCTAssertEqual(Analyse.cocher(t, 2, true), t)
    }

    func testPucesDeToutesSortes() {
        let t = "Courses\n• lait\n* pain\n1) oeufs\no beurre\n\n- seul\nfin"
        XCTAssertEqual(Analyse.suitesDePuces(t), [1..<5])
        XCTAssertTrue(Analyse.pucesEnTaches(t, 1..<5).hasPrefix("Courses\n- [ ] lait\n- [ ] pain\n- [ ] oeufs\n- [ ] beurre\n\n- seul"))
    }

    func testPasDePucesPourLesCases() {
        XCTAssertTrue(Analyse.suitesDePuces("- [ ] a\n- [ ] b").isEmpty)
        XCTAssertTrue(Analyse.suitesDePuces("---\n---").isEmpty)
    }

    func testImages() {
        XCTAssertEqual(Analyse.idImage("![capture](calepin:ab-12)"), "ab-12")
        XCTAssertNil(Analyse.idImage("![x](https://a.b/c.png)"))
    }

    func testTitres() {
        XCTAssertEqual(Analyse.titreAffiche("", "\n\n# Épicerie du samedi\n- lait"), "Épicerie du samedi")
        XCTAssertEqual(Analyse.titreAffiche("  Mon titre ", "x"), "Mon titre")
    }
}

/// The desktop's src/remember.rs date tests (Android's EcheancesTest.kt), ported.
final class EcheancesTests: XCTestCase {
    private let auj = Jour.de(2026, 12, 11)! // a Friday

    func testDatesDansLeTexte() {
        XCTAssertEqual(auj.jourSemaine, 5)
        XCTAssertEqual(Echeances.dansTexte("Appeler Marie demain 17h", auj), "2026-12-12T17:00")
        XCTAssertEqual(Echeances.dansTexte("payer le loyer lundi", auj), "2026-12-14")
        XCTAssertEqual(Echeances.dansTexte("rapport pour le 15 décembre", auj), "2026-12-15")
        XCTAssertEqual(Echeances.dansTexte("dentiste 3 janv à 9h30", auj), "2027-01-03T09:30")
        XCTAssertEqual(Echeances.dansTexte("renouveler 2027-02-01", auj), "2027-02-01")
        XCTAssertEqual(Echeances.dansTexte("party 24/12", auj), "2026-12-24")
        XCTAssertEqual(Echeances.dansTexte("meeting friday 3pm", auj), "2026-12-11T15:00")
        XCTAssertNil(Echeances.dansTexte("acheter du lait", auj))
        XCTAssertNil(Echeances.dansTexte("j'ai 15 ans", auj))
    }

    func testEnRetard() {
        let j = Jour.de(2026, 12, 2)!, midi = 12 * 3600
        XCTAssertFalse(Echeances.enRetard("2026-12-02", j, midi))
        XCTAssertTrue(Echeances.enRetard("2026-12-02T11:00", j, midi))
        XCTAssertTrue(Echeances.enRetard("2026-12-01", j, midi))
        XCTAssertFalse(Echeances.enRetard("", j, midi))
    }

    func testLibelles() {
        XCTAssertEqual(Echeances.libelle("2026-12-12T17:00", auj, false), "📅 demain 17 h")
        XCTAssertEqual(Echeances.libelle("2026-12-12T17:00", auj, true), "📅 tomorrow 5 PM")
        XCTAssertEqual(Echeances.libelle("2026-12-15", auj, false), "📅 15 décembre")
        XCTAssertEqual(Echeances.libelle("2027-01-01", auj, false), "📅 1er janvier 2027")
        XCTAssertEqual(Echeances.libelle("2027-01-03T09:30", auj, true), "📅 Jan 3, 2027 9:30 AM")
    }

    func testJours() {
        XCTAssertNil(Jour.de(2026, 2, 29))
        XCTAssertEqual(Jour.de(2028, 2, 28)!.plus(1).description, "2028-02-29")
        XCTAssertEqual(Jour.de(1970, 1, 1)!.numero, 0)
        XCTAssertEqual(Jour.depuisNumero(Jour.de(2026, 12, 31)!.numero + 1).description, "2027-01-01")
    }
}

/// The desktop's src/secrets.rs tests (Android's SecretsTest.kt), ported.
final class SecretsTests: XCTestCase {
    func testMotDePasseEtUtilisateurEtiquetes() {
        let t = "Banque\nUtilisateur : marie.tremblay\nMot de passe: hunter2\n"
        let c = Secrets.detecter(t)
        XCTAssertEqual(c.count, 2)
        XCTAssertEqual(c[0].genre, .utilisateur)
        XCTAssertEqual(c[0].valeur, "marie.tremblay")
        XCTAssertEqual(c[1].genre, .motDePasse)
        XCTAssertEqual(U16(t).sub(c[1].debut, c[1].fin), "hunter2")
    }

    func testSansEtiquette() {
        let c = Secrets.detecter("wifi Tr0ub4dor&3 et moi@exemple.ca, le 2024-01-02 à 10:30 #tag-2024")
        XCTAssertEqual(c.map { "\($0.genre)=\($0.valeur)" }, ["motDePasse=Tr0ub4dor&3", "courriel=moi@exemple.ca"])
    }

    func testMotsOrdinaires() {
        XCTAssertTrue(Secrets.detecter("Saint-Jean-Baptiste et l'Île-d'Orléans, version 1.2.3").isEmpty)
    }

    func testCourrielDeConnexion() { XCTAssertEqual(Secrets.detecter("login = a@b.co")[0].genre, .courriel) }

    func testEtiquetteCode() {
        let c = Secrets.detecter("CODE : 4821")
        XCTAssertEqual(c[0].genre, .motDePasse)
        XCTAssertEqual(c[0].valeur, "4821")
    }

    func testEmpreinteDuBureau() {
        // SHA-256("hunter2"), first 8 bytes: same fingerprint as the desktop's.
        XCTAssertEqual(Secrets.empreinte("hunter2"), "f52fbd32b2b3b86f")
    }

    func testMasquer() {
        let t = "Mot de passe : Bl3uet-Mtl!2026\nfin"
        XCTAssertEqual(Secrets.masquer(t, [Secrets.empreinte("Bl3uet-Mtl!2026")]), "Mot de passe : ••••••••\nfin")
    }
}

/// The export .zip: written here, read back (and the format the other apps read).
final class ZipTests: XCTestCase {
    func testAllerRetour() throws {
        var z = Zip.Ecrivain()
        z.ajouter("images/a.png", Data([1, 2, 3]))
        z.ajouter("calepin-export.json", Data("{\"calepin_export\":1}".utf8))
        let l = try Zip.lire(z.fin())
        XCTAssertEqual(l.map(\.0), ["images/a.png", "calepin-export.json"])
        XCTAssertEqual(l[0].1, Data([1, 2, 3]))
        XCTAssertEqual(Zip.crc32(Data("123456789".utf8)), 0xCBF4_3926)
    }

    /// A deflated .zip (as other tools write them, Python's zipfile here) imports.
    func testZipComprime() throws {
        let b64 = "UEsDBBQAAAAIAL10i13YzNviZwAAADMBAAATAAAAY2FsZXBpbi1leHBvcnQuanNvbqtWSk7MSS3IzItPrSjILypRsjLUUcrLL0ktVrKKrlbKTFGyUqoyVNJRKsksyUkFcqIyCwoOr0wFiiTlp1QCBZJyEhWGAwb6KLkoNbEkNQUcBrn5KZlpmSCOUW2sjlJmbmI6OExiawFQSwECFAMUAAAACAC9dItd2Mzb4mcAAAAzAQAAEwAAAAAAAAAAAAAAgAEAAAAAY2FsZXBpbi1leHBvcnQuanNvblBLBQYAAAAAAQABAEEAAACYAAAAAAA="
        let d = FileManager.default.temporaryDirectory.appendingPathComponent("calepin-zip-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: d) }
        let m = try Magasin(dossier: d)
        let (a, s) = try Echange.importer(m, Data(base64Encoded: b64)!)
        XCTAssertEqual(a, 1)
        XCTAssertEqual(s, 0)
        XCTAssertEqual(m.note("z1")?.title, "Zippée")
        // Exported here, read back: same notes, nothing applied twice.
        let (zip, n) = try Echange.exporter(m)
        XCTAssertEqual(n, 1)
        XCTAssertEqual(try Echange.importer(m, zip).1, 1)
    }

    func testBoucles() {
        let t = "Chalet\nLuc doit me revenir sur le prix du chalet.\nJe dois rappeler l'assurance pour le toit\nL'assurance couvre la grêle?\n\nJe vais au chalet samedi.\n- [ ] acheter du pain\nJe dois envoyer les photos à Julie ✓\nIl fait beau."
        let l = Analyse.boucles(t)
        XCTAssertEqual(l.map(\.ligne), [1, 2, 3])
        XCTAssertEqual(l.map(\.genre), [.attente, .promesse, .question])
        XCTAssertEqual(l[0].personne, "Luc")
        XCTAssertNil(l[1].personne)
        XCTAssertEqual(Analyse.boucles("- I'll send Dana the quote").first?.personne, "Dana")
        XCTAssertTrue(Analyse.boucles("Pourquoi le loup se gare?\nParce que.").isEmpty)
        XCTAssertEqual(Analyse.boucles(Analyse.fermerBoucle(t, 1)).count, 2)
        XCTAssertTrue(Analyse.repondABoucle(l[0], "Luc a confirmé 900 $ pour le chalet"))
        XCTAssertFalse(Analyse.repondABoucle(l[0], "Julie a confirmé 900 $ pour le chalet"))
        XCTAssertTrue(Analyse.repondABoucle(l[1], "Appelé l'assurance : le toit est couvert"))
        XCTAssertFalse(Analyse.repondABoucle(l[1], "Le toit du garage fuit"))
    }

    func testSujets() {
        let t = "Réunion #travail\nbudget\n\nsuite #travail\n\nRecette #cuisine\nfarine"
        XCTAssertEqual(Analyse.sections(t).count, 2)
        XCTAssertEqual(Analyse.sections(t)[1].tags, ["cuisine"])
        XCTAssertNil(Analyse.suggestionSeparer("juste #un sujet\n\nencore"))
        let u = "Épicerie\n- [ ] lait\n- [ ] pain\n\nSouper de Noël\nRéserver le restaurant, demander à Luc pour le vin.\n\nGarage\nChanger les pneus avant l'hiver."
        XCTAssertEqual(Analyse.sections(u).map(\.titre), ["Épicerie", "Souper de Noël", "Garage"])
        XCTAssertEqual(Analyse.texteSection(u, Analyse.sections(u)[1].lignes), "Souper de Noël\nRéserver le restaurant, demander à Luc pour le vin.")
        XCTAssertEqual(Analyse.sections("Réunion lundi avec Luc sur le budget.\nVacances :\nRéserver le chalet au lac en juillet").count, 2)
        XCTAssertNil(Analyse.suggestionSeparer("Le budget de la cuisine dépasse.\n\nRevoir le budget des armoires de cuisine avec Gagnon."))
        XCTAssertNil(Analyse.suggestionSeparer("Appeler le garage pour les pneus.\n\nMerci!"))
        XCTAssertEqual(Analyse.sansSection("a\n\nb\nc", 2..<3), "a\n\nc")
        XCTAssertEqual(Analyse.sections("# Interface\nLe thème\n\n# Souper\nRéserver").count, 2)
    }

    func testLesCiseauxSurUneSelection() {
        let t = "Épicerie\n- pain\n\nIdées #cadeaux\nun livre\n"
        let c = Analyse.decouper(t, 2, 4)
        XCTAssertEqual(c?.lignes, 3..<5)
        XCTAssertEqual(c?.titre, "Idées #cadeaux")
        XCTAssertEqual(c?.tags, ["cadeaux"])
        XCTAssertEqual(Analyse.sansSection(t, 3..<5), "Épicerie\n- pain")
        XCTAssertNil(Analyse.decouper(t, 0, 4))
        XCTAssertNil(Analyse.decouper(t, 2, 2))
    }

    func testTachesQuiContinuent() {
        XCTAssertEqual(Analyse.continuerTaches("- [ ] lait", "- pain"), "- [ ] pain")
        XCTAssertEqual(Analyse.continuerTaches("- [x] lait", "  * pain "), "  - [ ] pain")
        XCTAssertEqual(Analyse.continuerTaches("- [ ] lait", "• œufs"), "- [ ] œufs")
        XCTAssertNil(Analyse.continuerTaches("lait", "- pain"))
        XCTAssertNil(Analyse.continuerTaches("- [ ] lait", "- "))
        XCTAssertNil(Analyse.continuerTaches("- [ ] lait", "---"))
        XCTAssertNil(Analyse.continuerTaches("- [ ] lait", "-5 degrés"))
        XCTAssertNil(Analyse.continuerTaches("- [ ] lait", "- [ ] pain"))
        XCTAssertNil(Analyse.continuerTaches("- [ ] lait", "pain"))
        let t = "Courses\n- [ ] lait\n- pain"
        let r = Analyse.avantRetour(t, (t as NSString).length)
        XCTAssertEqual(r?.0, NSRange(location: 19, length: 6))
        XCTAssertEqual(r?.1, "- [ ] pain")
        XCTAssertNil(Analyse.avantRetour("- pain", 6))
        XCTAssertNil(Analyse.avantRetour(t, 5))
    }
}

final class ArchiveTests: XCTestCase {
    func testDelaiEtSynchro() throws {
        var n = Note.nouvelle("Épicerie", "- [x] Pain")
        XCTAssertTrue(suggererArchive(n.title, n.body))
        n.archive = "done"
        n.actualiserArchive(10)
        n = try Json.note(Json.note(n))
        n.actualiserArchive(20)
        XCTAssertFalse(n.archivee(86_400_009))
        XCTAssertTrue(n.archivee(86_400_010))
        n.body = "- [ ] Pain"
        var expiree = n
        expiree.actualiserArchive(86_400_011)
        XCTAssertTrue(expiree.archivee(86_400_011))
        n.actualiserArchive(30)
        XCTAssertNil(n.echeanceArchive)
        n.archive = "at:40"
        n.actualiserArchive(35)
        XCTAssertTrue(n.archivee(40))
        n.deleted = true
        n.actualiserArchive(50)
        XCTAssertEqual(n.archive, "off")
    }
}

final class AssistantTests: XCTestCase {
    func testPageChiffreeEtCache() throws {
        let d = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: d) }
        let m = try Magasin(dossier: d)
        var note = m.enregistrer(Note.nouvelle("Test", "Appeler la clinique"))
        let rev = m.meta("rev")
        let coffre = Coffre.generer()
        let item = AnalyseAssistant(id: note.id, fingerprint: AnalyseAssistant.empreinte(note), updated: 20,
            points: [Suggestion(texte: "Appeler demain", genre: "suivi", echeance: "2026-12-19")])
        let page = PageAssistant(kind: "assistant", device: "pc", since: 0, cursor: 20, items: [item])
        let blob = try coffre.sceller(JSONEncoder().encode(page))
        XCTAssertThrowsError(try PageAssistant.ouvrir(Coffre.generer(), blob, "pc", 0))
        XCTAssertThrowsError(try PageAssistant.ouvrir(coffre, blob, "autre", 0))
        XCTAssertThrowsError(try PageAssistant.ouvrir(coffre, blob, "pc", 1))
        let p = try PageAssistant.ouvrir(coffre, blob, "pc", 0)
        XCTAssertEqual(try m.recevoirAnalyses(p, "curseur"), 1)
        XCTAssertEqual(m.meta("curseur"), "20")
        XCTAssertEqual(m.meta("rev"), rev)
        XCTAssertEqual(try m.recevoirAnalyses(p, "curseur"), 0)
        XCTAssertEqual(m.analyse(note.id)?.suggestions(note).first?.texte, "Appeler demain")
        note.body += "!"
        XCTAssertTrue(item.suggestions(note).isEmpty)
        m.enregistrer(note)
        XCTAssertNil(m.analyse(note.id))
    }

    func testFaitEtRappel() {
        XCTAssertTrue(Suggestion.visible(nil, 100))
        XCTAssertFalse(Suggestion.visible("fait", 100))
        XCTAssertFalse(Suggestion.visible("plus_tard:101", 100))
        XCTAssertTrue(Suggestion.visible("plus_tard:101", 101))
        XCTAssertEqual(Suggestion.rappel, 10_800_000)
    }
}

final class InvitationTests: XCTestCase {
    func testLiens() {
        let cle = String(repeating: "a", count: 43)
        XCTAssertEqual(invitation("https://calepinnote.net/n/#" + cle), cle)
        XCTAssertEqual(invitation("calepin://shared/#" + cle), cle)
        XCTAssertNil(invitation("https://example.org/n/#" + cle))
        XCTAssertNil(invitation("https://calepinnote.net/n/#" + cle + "/"))
    }
}

final class IndicateursPartageTests: XCTestCase {
    @MainActor func testSynchroPartage() throws {
        let prefs = UserDefaults.standard
        let avant = prefs.data(forKey: "share_links")
        let nom = prefs.string(forKey: "share_name")
        let date = prefs.object(forKey: "share_named")
        defer { prefs.set(nom, forKey: "share_name"); prefs.set(date, forKey: "share_named") }
        prefs.removeObject(forKey: "share_name")
        prefs.removeObject(forKey: "share_named")
        let retires = prefs.stringArray(forKey: "share_revoked")
        defer { prefs.set(avant, forKey: "share_links"); prefs.set(retires, forKey: "share_revoked") }
        prefs.removeObject(forKey: "share_links")
        prefs.removeObject(forKey: "share_revoked")
        let c = Coffre.generer()
        let etat = Partages()
        let id = String(repeating: "a", count: 43)
        let lien = ["source":"original", "name":"Alice", "invite":id, "key":String(repeating:"b", count:43), "title":"Test"]
        func paquet(_ liens: [[String:String]], _ retires: [String]) throws -> String {
            try c.sceller(JSONSerialization.data(withJSONObject: ["kind":"shares-v1","links":liens,"revoked":retires,"name":"Émile","named":1]))
        }
        let original = try paquet([lien], [])
        XCTAssertNil(try etat.recevoir(c, original))
        XCTAssertTrue(etat.partagee("original"))
        XCTAssertEqual(prefs.string(forKey: "share_name"), "Émile")
        XCTAssertNotNil(try etat.recevoir(c, paquet([], [])))
        XCTAssertNil(try etat.recevoir(c, paquet([], [id])))
        XCTAssertNotNil(try etat.recevoir(c, original))
        XCTAssertEqual(etat.nombre, 0)
    }

    @MainActor func testLiensCreesRecusEtRetires() async throws {
        let prefs = UserDefaults.standard
        let avant = prefs.data(forKey: "share_links")
        defer { prefs.set(avant, forKey: "share_links") }
        let cree = ["source":"original", "name":"Alice", "invite":"public", "key":"local", "title":"Liste"]
        let recu = ["source":"", "name":"Bob", "invite":"recu", "key":"recu", "title":"Liste"]
        prefs.set(try JSONEncoder().encode([cree, recu]), forKey: "share_links")
        let etat = Partages()
        XCTAssertEqual(etat.nombre, 2)
        XCTAssertTrue(etat.partagee("original"))
        XCTAssertFalse(etat.partagee("autre"))
        etat.consulter("original")
        XCTAssertEqual(etat.destination?.invite, "public")
        prefs.set(try JSONEncoder().encode([recu]), forKey: "share_links")
        let apres = Partages()
        XCTAssertEqual(apres.nombre, 1)
        XCTAssertFalse(apres.partagee("original"))
    }
}
