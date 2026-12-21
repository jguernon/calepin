import XCTest

/// Real fingers on the real screens, in French, with notes made for it.
final class EcranTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    private func lancer(_ args: [String]) {
        app.launchArguments = ["-langue", "fr", "-AppleLanguages", "(fr)"] + args
        app.launch()
    }

    private func photo(_ nom: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = nom
        a.lifetime = .keepAlways
        add(a)
    }

    private func attendre(_ e: XCUIElement, _ f: StaticString = #filePath, _ l: UInt = #line) {
        XCTAssertTrue(e.waitForExistence(timeout: 12), "\(e)", file: f, line: l)
    }

    private var corps: XCUIElement { app.textViews.firstMatch }

    /// A list of amounts: the question, « Ajouter le total », and the sum that follows.
    func testTotal() {
        lancer(["-essaiNouvelle", "Loyer 900 $¶Épicerie 120,50 $¶Rabais -20 $"])
        attendre(app.buttons["Ajouter le total"])
        photo("total-1-question")
        app.buttons["Ajouter le total"].tap()
        sleep(2)
        XCTAssertEqual(corps.value as? String, "Loyer 900 $\nÉpicerie 120,50 $\nRabais -20 $\n\nTotal = 1\u{a0}000,50\u{a0}$")
        // The cursor waits on the empty line: typing goes on there.
        app.typeText("Essence 60")
        sleep(2)
        XCTAssertEqual(corps.value as? String, "Loyer 900 $\nÉpicerie 120,50 $\nRabais -20 $\nEssence 60\n\nTotal = 1\u{a0}060,50\u{a0}$")
        photo("total-2-suite")
    }

    func testAssistant() {
        lancer(["-essaiNouvelle", "Appeler la clinique et réserver une salle", "-essaiAssistant", "YES"])
        let icone = app.buttons["assistant-raccourci"]
        attendre(icone)
        icone.tap()
        attendre(app.staticTexts["Appeler la clinique"])
        photo("assistant")
        app.buttons["Fait"].firstMatch.tap()
        attendre(app.staticTexts["Réserver une salle"])
        app.buttons["Plus tard (3 h)"].firstMatch.tap()
        attendre(app.staticTexts["Rien à afficher pour le moment."])
        app.buttons["Fermer"].tap()
        XCTAssertTrue(icone.waitForNonExistence(timeout: 4))
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["À retenir"])
        app.buttons["À retenir"].tap()
        attendre(app.staticTexts["Rien à afficher pour le moment."])
    }

    func testPartager() {
        lancer(["-essaiNouvelle", "Liste partagée¶Pain et lait"])
        attendre(app.buttons["Actions de la note"])
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["Partager"])
        app.buttons["Partager"].tap()
        attendre(app.textFields["Ton nom"])
        attendre(app.buttons["Visionner"])
        attendre(app.buttons["Collaborer · ajouter sans effacer"])
        app.buttons["Fermer"].tap()
        attendre(app.buttons["Actions de la note"])
    }

    func testArchive() {
        lancer(["-essaiNouvelle", "Épicerie¶- [ ] Pain¶- [ ] Lait"])
        attendre(app.buttons["Archivage"])
        app.buttons["Archivage"].tap()
        attendre(app.buttons["Archiver maintenant"])
        app.buttons["Archiver maintenant"].tap()
        attendre(app.staticTexts["Note archivée"])
        app.buttons["Restaurer"].tap()
        XCTAssertTrue(app.staticTexts["Note archivée"].waitForNonExistence(timeout: 4))
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["Archivage"])
    }

    /// « Non merci », then a change of mind in the overflow menu.
    func testBoutons() {
        lancer(["-essaiNouvelle", "Loyer 900 $¶Épicerie 120 $¶¶pain¶lait"])
        attendre(app.buttons["Non merci"])
        app.buttons["Non merci"].tap()
        sleep(1)
        photo("boutons-1")
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["Faire le total des montants"])
        app.buttons["Faire le total des montants"].tap()
        sleep(2)
        let total = "Loyer 900 $\nÉpicerie 120 $\n\nTotal = 1\u{a0}020\u{a0}$\n\n"
        XCTAssertEqual(corps.value as? String, total + "pain\nlait")
        photo("boutons-2-total")
        // The cursor waits on the empty line under the amounts: a first checkbox there.
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["En faire une liste de tâches"])
        app.buttons["En faire une liste de tâches"].tap()
        sleep(1)
        app.typeText("Payer Hydro")
        sleep(1)
        XCTAssertEqual(corps.value as? String, total.replacingOccurrences(of: "$\n\nTotal", with: "$\n- [ ] Payer Hydro\n\nTotal") + "pain\nlait")
        photo("boutons-3-liste")
        app.buttons["Actions de la note"].tap()
        attendre(app.buttons["Séparer en notes (ou la sélection)"])
    }

    /// Two fingers change the size of this note's text, and it is kept.
    func testPincer() {
        lancer(["-essaiNouvelle", "Acheter du pain¶Appeler Julie", "-taille", "16"])
        attendre(corps)
        sleep(2)
        app.scrollViews.firstMatch.pinch(withScale: 1.8, velocity: 2)
        sleep(1)
        photo("pincer-1-apres")
        let taille = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Taille du texte : '")).firstMatch
        XCTAssertTrue(taille.exists)
    }

    /// Slide right: done; slide left: bottom of the list.
    func testGlisser() {
        lancer(["-essaiNouvelle", "Liste¶- [ ] lait¶- [ ] pain¶- [ ] café", "-taches_style", "glisser", "-taches_sens", "droite", "-essaiTachesNote", "YES"])
        let lait = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'lait'")).firstMatch
        attendre(lait)
        sleep(2)
        photo("glisser-1-avant")
        func glisser(_ mot: String, _ dx: CGFloat) {
            let e = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", mot)).firstMatch
            let d = e.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            d.press(forDuration: 0.05, thenDragTo: d.withOffset(CGVector(dx: dx, dy: 0)))
            sleep(1)
        }
        glisser("lait", -130)
        glisser("pain", 130)
        photo("glisser-2-apres")
        app.buttons.matching(NSPredicate(format: "label CONTAINS 'Note'")).firstMatch.tap()
        sleep(1)
        XCTAssertEqual(corps.value as? String, "Liste\n- [x] pain\n- [ ] café\n- [ ] lait")
    }

    /// The + widget's link: the card, kept by « Enregistrer ».
    func testNoteRapide() {
        lancer([])
        app.open(URL(string: "calepin://note-rapide")!)
        let champ = app.textViews["noteRapide"]
        attendre(champ)
        sleep(1)
        app.typeText("Idée rapide")
        photo("rapide-1-carte")
        app.buttons["Enregistrer"].tap()
        attendre(app.staticTexts["Idée rapide"].firstMatch)
        photo("rapide-2-liste")
    }

    /// The settings read to their end, above the bottom bar.
    func testReglages() {
        lancer(["-essaiVue", "reglages", "-taches_style", "glisser", "-taille", "20"])
        attendre(app.staticTexts["Langue"])
        app.swipeUp()
        sleep(1)
        photo("reglages-1-taille")
        for _ in 0..<6 { app.swipeUp() }
        sleep(1)
        photo("reglages-2-fin")
    }

    /// The date scrubber ends above the bottom bar and the + button.
    func testTemps() {
        lancer(["-essaiVue", "temps", "-essaiGlissiere", "1.0"])
        sleep(3)
        photo("temps")
    }

    /// The list widgets on the home screen: shown, a task settled there, applied by the app.
    func testWidgets() {
        lancer(["-essaiNouvelle", "Semaine¶- [ ] Appeler Luc demain¶- [ ] Payer Hydro¶¶Julie doit me revenir pour le chalet."])
        sleep(3)
        let ecran = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        XCUIDevice.shared.press(.home)
        sleep(2)
        for (k, nom) in ["Échéances", "Boucles ouvertes"].enumerated() {
            ecran.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.72)).press(forDuration: 2)
            sleep(1)
            let modifier = ecran.buttons.matching(NSPredicate(format: "label IN {'Modifier', 'Edit'}")).firstMatch
            attendre(modifier)
            modifier.tap()
            let ajouter = ecran.buttons.matching(NSPredicate(format: "label IN {'Ajouter un widget', 'Add Widget'}")).firstMatch
            attendre(ajouter)
            ajouter.tap()
            let cherche = ecran.searchFields.firstMatch
            attendre(cherche)
            cherche.tap()
            cherche.typeText("Calepin")
            sleep(2)
            photo("widgets-\(k)-galerie")
            let choix = ecran.descendants(matching: .any).matching(NSPredicate(format: "label == 'Calepin'")).allElementsBoundByIndex.first { $0.isHittable && $0.frame.minY > cherche.frame.maxY }
            XCTAssertNotNil(choix)
            choix?.tap()
            sleep(2)
            // Note rapide (small, lock screen aside), then Échéances ×3, Boucles ×3.
            for _ in 0..<(k == 0 ? 2 : 5) { ecran.swipeLeft(); sleep(1) }
            photo("widgets-\(k)-\(nom)")
            let b = ecran.buttons.matching(NSPredicate(format: "label CONTAINS 'Ajouter le widget' OR label CONTAINS 'Add Widget'")).firstMatch
            attendre(b)
            b.tap()
            sleep(2)
            XCUIDevice.shared.press(.home)
            sleep(2)
        }
        photo("widgets-2-accueil")
        let faire = ecran.buttons.matching(NSPredicate(format: "label CONTAINS 'Marquer fait · Appeler Luc'")).firstMatch
        attendre(faire)
        faire.tap()
        sleep(3)
        photo("widgets-3-regle")
        XCTAssertFalse(faire.exists)
        app.activate()
        sleep(2)
        XCTAssertTrue((corps.value as? String)?.contains("- [x] Appeler Luc demain") ?? false, "\(String(describing: corps.value))")
    }
}
