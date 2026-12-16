import XCTest
@testable import Calepin

/// The desktop's src/totals.rs tests, ported.
final class TotauxTests: XCTestCase {
    /// The total of a list, plain spaces for reading.
    private func total(_ t: String) -> String { Totaux.apercu(t, 0, false).replacingOccurrences(of: "\u{a0}", with: " ") }

    func testMontantsEcritsDeToutesLesFacons() {
        let l: [(String, String)] = [
            ("Loyer 900 $", "900 $"),
            ("Loyer 900$", "900 $"),
            ("Loyer : 1 250,75 $ par mois", "1 250,75 $"),
            ("$1,250.75 rent", "1 250,75 $"),
            ("Épicerie 120", "120"),
            ("- Épicerie 120,5", "120,50"),
            ("- [x] Lait 4,50 #maison", "4,50"),
            ("20 CAD", "20 CAD"),
            ("CAD 20", "20 CAD"),
            ("CA$20", "20 CAD"),
            ("20 $ US taxi", "20 USD"),
            ("Hôtel 99.99usd", "99,99 USD"),
            ("Musée 12 €", "12 €"),
            ("Rabais -20 $", "-20 $"),
            ("-$20 coupon", "-20 $"),
            ("+50 vente", "50"),
            ("−15", "-15"),
            ("3 x 15 $", "45 $"),
            ("2x 4,25", "8,50"),
            ("1. Sapin 60 piastres", "60 $"),
            ("Armoires : 14 200 $ (taxes incluses)", "14 200 $"),
            ("Loyer - 900 $", "900 $"),
            ("14.200 €", "14 200 €"),
            ("0,125 $", "0,13 $"),
        ]
        for (t, somme) in l { XCTAssertEqual(total(t), somme, t) }
    }

    func testLesAutresNombres() {
        for t in [
            "Lait 2 %",
            "350 °F, 35 minutes.",
            "Rendez-vous à 17:30",
            "Souper le 15 décembre 2026",
            "514-555-1234",
            "514 555 1234",
            "Tél : 5145551234",
            "Ouvert 9h",
            "½ tasse de lait",
            "2 tasses de farine",
            "Version 2",
            "Mot de passe : 1234",
            "#123",
            "Filtre 1/2",
            "24/12",
            "https://x.com/20",
            "![photo](calepin:12)",
            "v2",
        ] { XCTAssertNil(Totaux.rafraichir("\(t)\nTotal =", false), t) }
    }

    func testSignesEtDevises() {
        XCTAssertEqual(total("+ Paye 2000\n- Loyer 900\n- 100 $"), "1 000 $")
        XCTAssertEqual(total("- Loyer 900\n- Épicerie 100"), "1 000")
        XCTAssertEqual(total("Loyer 900 $\nÉpicerie 100"), "1 000 $")
        XCTAssertEqual(total("10 $\n20 CAD\n5"), "35 CAD")
        XCTAssertEqual(total("10 $\n20 $\n5 USD"), "30 $ + 5 USD")
        XCTAssertEqual(total("0,10 $\n0,20 $"), "0,30 $")
    }

    func testPropose() {
        XCTAssertEqual(Totaux.proposer("Budget\nLoyer 900 $\nÉpicerie 120 $"), 0)
        XCTAssertEqual(Totaux.proposer("Loyer 900\nÉpicerie 120"), 0)
        XCTAssertEqual(Totaux.proposer("# Avant\nx\n# Dépenses\n12,50\n7,25"), 3)
        XCTAssertEqual(Totaux.proposer("Loyer 900 $"), nil)
        XCTAssertEqual(Totaux.proposer("Points :\n1. Lancement de la version 2\n2. Budget 2027\n3. Vacances\nla salle 4 est prise\nOn est 12"), nil)
        XCTAssertEqual(Totaux.proposer("Loyer 900 $\nÉpicerie 120 $\n\nTotal = 1 020 $"), nil)
        let date = "200$ le 17 Déc\n1000$ le 22 Déc\nreste "
        XCTAssertEqual(Totaux.proposer(date), 0)
        XCTAssertEqual(total(date), "1 200 $")
    }

    func testAjoute() {
        var r = Totaux.ajouter("Loyer 900 $\nÉpicerie 120 $", 0, false)
        XCTAssertEqual(r?.0, "Loyer 900 $\nÉpicerie 120 $\n\nTotal = 1\u{a0}020\u{a0}$")
        XCTAssertEqual(r?.1, 2)
        r = Totaux.ajouter("Loyer 900 $\nÉpicerie 120 $\n\n#maison", 0, true)
        XCTAssertEqual(r?.0, "Loyer 900 $\nÉpicerie 120 $\n\nTotal = $1,020\n\n#maison")
        XCTAssertEqual(r?.1, 2)
    }

    func testLeBoutonTrouveLaListe() {
        let deux = "# Avant\n10 $\n20 $\n# Dépenses\n12,50\n7,25\n# Vide\nx"
        XCTAssertEqual([1, 4, 7].map { Totaux.aAdditionner(deux, $0) }, [1, 4, 1])
        XCTAssertEqual(Totaux.aAdditionner("Loyer 900 $", 0), 0)
        XCTAssertNil(Totaux.aAdditionner("Bonjour", 0))
        XCTAssertNil(Totaux.aAdditionner("900 $\n120 $\n\nTotal = 1 020 $", 0))
        XCTAssertEqual(Totaux.aAdditionner("900 $\n120 $\n\nTotal = 1 020 $\n5 €", 0), 4)
    }

    func testLeBoutonListe() {
        func texte(_ t: String, _ ligne: Int) -> String? { Analyse.mettreEnTaches(t, ligne, ligne, choisi: false)?.0 }
        XCTAssertEqual(texte("Bonjour\n- pain\n- lait", 0), "Bonjour\n- [ ] pain\n- [ ] lait")
        XCTAssertEqual(texte("Salut\n\nÉpicerie :\npain\n  lait\n- [x] œufs\n#maison\n\nfin", 4),
                       "Salut\n\nÉpicerie :\n- [ ] pain\n  - [ ] lait\n- [x] œufs\n#maison\n\nfin")
        XCTAssertEqual(Analyse.mettreEnTaches("a1\nb1\nc1\n- x\n- y", 0, 1, choisi: true)?.0, "- [ ] a1\n- [ ] b1\nc1\n- x\n- y")
        XCTAssertEqual(Analyse.mettreEnTaches("", 0, 0, choisi: false)?.1, 0)
        XCTAssertEqual(texte("Bonjour\n", 1), "Bonjour\n- [ ] ")
        XCTAssertNil(texte("+ Paye 2000\n- Loyer 900\n\nTotal = 1 100", 1))
        XCTAssertNil(texte("- [ ] pain\n- [ ] lait", 0))
        XCTAssertNil(texte("# Titre", 0))
    }

    func testTientLeTotalAJour() {
        XCTAssertEqual(Totaux.rafraichir("900 $\n120 $\n4,50 $\nTotal = 1 020 $", false), "900 $\n120 $\n4,50 $\n\nTotal = 1\u{a0}024,50\u{a0}$")
        XCTAssertEqual(Totaux.rafraichir("900 $\n200 $\n\nTotal = $1,020\nfin", false), "900 $\n200 $\n\nTotal = $1,100\nfin")
        XCTAssertEqual(Totaux.rafraichir("1 $\n2 $\n\ntotal =\n5 €\n5 €\n\nTotal = 1 €", false), "1 $\n2 $\n\nTotal = 3\u{a0}$\n5 €\n5 €\n\nTotal = 10\u{a0}€")
        XCTAssertNil(Totaux.rafraichir("Total = 5", false))
        XCTAssertNil(Totaux.rafraichir("Total : 5\n1 $\n2 $", false))
        for (d, en) in [("CAD", false), ("CAD", true), ("", true), ("", false)] {
            for n in ["900,25", "1200"] {
                let t = Totaux.rafraichir("\(n) \(d)\n920 \(d)\n\nTotal =", en)!
                XCTAssertNil(Totaux.rafraichir(t, !en), t)
            }
        }
    }

    func testUnTotalNEstPasUnSujet() {
        XCTAssertNil(Analyse.suggestionSeparer("Dépenses de décembre\nLoyer 900 $\nÉpicerie 120 $\n\nTotal = 1 020 $\n\n#maison"))
    }

    /// The desktop's `task_goes_to_the_bottom_of_its_list`.
    func testTacheAuBas() {
        let x = "Liste\n- [ ] a\n  - [ ] a1\n  détail\n- [ ] b\n\n- [x] c\nfin\n# Autre\n- [ ] d"
        XCTAssertEqual(Analyse.tacheAuBas(x, 1), "Liste\n- [ ] b\n\n- [x] c\n- [ ] a\n  - [ ] a1\n  détail\nfin\n# Autre\n- [ ] d")
        for l in [6, 2, 0, 9, 99] { XCTAssertEqual(Analyse.tacheAuBas(x, l), x) }
        XCTAssertEqual(Analyse.tacheAuBas("- [ ] a\n  - [ ] x\n  - [ ] y\n- [ ] b", 1), "- [ ] a\n  - [ ] y\n  - [ ] x\n- [ ] b")
        XCTAssertEqual(Analyse.tacheAuBas("- [ ] a\n- [ ] b\n", 0), "- [ ] b\n- [ ] a\n")
    }

    func testTailles() {
        XCTAssertEqual(TailleTexte.ligne(16), 25)
        XCTAssertEqual(TailleTexte.lire("22"), 22)
        XCTAssertEqual(TailleTexte.lire("900"), TailleTexte.max)
        XCTAssertNil(TailleTexte.lire(""))
        XCTAssertNil(TailleTexte.lire(nil))
    }
}
