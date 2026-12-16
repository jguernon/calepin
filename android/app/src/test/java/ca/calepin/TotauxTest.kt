package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The desktop's src/totals.rs tests, ported. */
class TotauxTest {
    /** The total of a list, plain spaces for reading. */
    private fun total(t: String) = Totaux.apercu(t, 0, false).replace('\u00a0', ' ')

    @Test
    fun montants_ecrits_de_toutes_les_facons() {
        for ((l, somme) in listOf(
            "Loyer 900 \$" to "900 \$",
            "Loyer 900\$" to "900 \$",
            "Loyer : 1 250,75 \$ par mois" to "1 250,75 \$",
            "\$1,250.75 rent" to "1 250,75 \$",
            "Épicerie 120" to "120",
            "- Épicerie 120,5" to "120,50",
            "- [x] Lait 4,50 #maison" to "4,50",
            "20 CAD" to "20 CAD",
            "CAD 20" to "20 CAD",
            "CA\$20" to "20 CAD",
            "20 \$ US taxi" to "20 USD",
            "Hôtel 99.99usd" to "99,99 USD",
            "Musée 12 €" to "12 €",
            "Rabais -20 \$" to "-20 \$",
            "-\$20 coupon" to "-20 \$",
            "+50 vente" to "50",
            "−15" to "-15",
            "3 x 15 \$" to "45 \$",
            "2x 4,25" to "8,50",
            "1. Sapin 60 piastres" to "60 \$",
            "Armoires : 14 200 \$ (taxes incluses)" to "14 200 \$",
            "Loyer - 900 \$" to "900 \$",
            "14.200 €" to "14 200 €",
            "0,125 \$" to "0,13 \$",
        )) assertEquals(l, somme, total(l))
    }

    @Test
    fun les_autres_nombres() {
        for (l in listOf(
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
        )) assertEquals(l, 0, Totaux.rafraichir("$l\nTotal =", false)?.length ?: 0)
    }

    @Test
    fun signes_et_devises() {
        assertEquals("1 000 \$", total("+ Paye 2000\n- Loyer 900\n- 100 \$"))
        assertEquals("1 000", total("- Loyer 900\n- Épicerie 100"))
        assertEquals("1 000 \$", total("Loyer 900 \$\nÉpicerie 100"))
        assertEquals("35 CAD", total("10 \$\n20 CAD\n5"))
        assertEquals("30 \$ + 5 USD", total("10 \$\n20 \$\n5 USD"))
        assertEquals("0,30 \$", total("0,10 \$\n0,20 \$"))
    }

    @Test
    fun propose() {
        assertEquals(0, Totaux.proposer("Budget\nLoyer 900 \$\nÉpicerie 120 \$"))
        assertEquals(0, Totaux.proposer("Loyer 900\nÉpicerie 120"))
        assertEquals(3, Totaux.proposer("# Avant\nx\n# Dépenses\n12,50\n7,25"))
        assertEquals(null, Totaux.proposer("Loyer 900 \$"))
        assertEquals(null, Totaux.proposer("Points :\n1. Lancement de la version 2\n2. Budget 2027\n3. Vacances\nla salle 4 est prise\nOn est 12"))
        assertEquals(null, Totaux.proposer("Loyer 900 \$\nÉpicerie 120 \$\n\nTotal = 1 020 \$"))
    }

    @Test
    fun ajoute() {
        assertEquals("Loyer 900 \$\nÉpicerie 120 \$\n\nTotal = 1\u00a0020\u00a0\$" to 2, Totaux.ajouter("Loyer 900 \$\nÉpicerie 120 \$", 0, false))
        assertEquals("Loyer 900 \$\nÉpicerie 120 \$\n\nTotal = \$1,020\n\n#maison" to 2, Totaux.ajouter("Loyer 900 \$\nÉpicerie 120 \$\n\n#maison", 0, true))
    }

    @Test
    fun le_bouton_trouve_la_liste() {
        val deux = "# Avant\n10 \$\n20 \$\n# Dépenses\n12,50\n7,25\n# Vide\nx"
        assertEquals(listOf(1, 4, 1), listOf(1, 4, 7).map { Totaux.aAdditionner(deux, it) })
        assertEquals(0, Totaux.aAdditionner("Loyer 900 \$", 0))
        assertNull(Totaux.aAdditionner("Bonjour", 0))
        assertNull(Totaux.aAdditionner("900 \$\n120 \$\n\nTotal = 1 020 \$", 0))
        assertEquals(4, Totaux.aAdditionner("900 \$\n120 \$\n\nTotal = 1 020 \$\n5 €", 0))
    }

    @Test
    fun tient_le_total_a_jour() {
        assertEquals("900 \$\n120 \$\n4,50 \$\n\nTotal = 1\u00a0024,50\u00a0\$", Totaux.rafraichir("900 \$\n120 \$\n4,50 \$\nTotal = 1 020 \$", false))
        assertEquals("900 \$\n200 \$\n\nTotal = \$1,100\nfin", Totaux.rafraichir("900 \$\n200 \$\n\nTotal = \$1,020\nfin", false))
        assertEquals("1 \$\n2 \$\n\nTotal = 3\u00a0\$\n5 €\n5 €\n\nTotal = 10\u00a0€", Totaux.rafraichir("1 \$\n2 \$\n\ntotal =\n5 €\n5 €\n\nTotal = 1 €", false))
        assertNull(Totaux.rafraichir("Total = 5", false))
        assertNull(Totaux.rafraichir("Total : 5\n1 \$\n2 \$", false))
        for ((d, en) in listOf("CAD" to false, "CAD" to true, "" to true, "" to false)) for (n in listOf("900,25", "1200")) {
            val t = Totaux.rafraichir("$n $d\n920 $d\n\nTotal =", en)!!
            assertNull(t, Totaux.rafraichir(t, !en))
        }
    }

    @Test
    fun un_total_n_est_pas_un_sujet() {
        val t = "Dépenses de décembre\nLoyer 900 \$\nÉpicerie 120 \$\n\nTotal = 1 020 \$\n\n#maison"
        assertNull(Analyse.suggestionSeparer(t))
    }
}
