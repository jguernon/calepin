package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The desktop's src/analysis.rs tests, ported. */
class AnalyseTest {
    @Test
    fun conflitSimultane() {
        val a = Note("id", body = "Ｚ", created = 1, modified = 2)
        val b = a.copy(body = "😀")
        assertTrue(b.prioritaireSur(a))
        assertTrue(!a.prioritaireSur(b))
        assertTrue(!b.prioritaireSur(b))
        assertTrue(a.copy(deleted = true).prioritaireSur(b))
        assertTrue(a.copy(modified = 3).prioritaireSur(b))
    }

    @Test
    fun hashtags() {
        val t = "# Titre\nVoir #projet et #Épicerie, pas #123 ni a#b ni #fff-\nhttp://x.com/#frag"
        assertEquals(listOf("fff", "projet", "épicerie"), Analyse.hashtags(t))
    }

    @Test
    fun mots() {
        assertEquals(4, Analyse.mots("Bonjour, le monde ! — 42"))
    }

    @Test
    fun taches_et_bascule() {
        val t = "x\n- [ ] lait\n- [x] pain\n"
        assertEquals(2, Analyse.taches(t).size)
        assertEquals("x\n- [x] lait\n- [x] pain\n", Analyse.basculer(t, 1))
        assertEquals("x\n- [ ] lait\n- [ ] pain\n", Analyse.basculer(t, 2))
        assertEquals(t, Analyse.cocher(t, 2, true))
    }

    @Test
    fun tache_au_bas_de_sa_liste() {
        val t = "Liste\n- [ ] a\n  - [ ] a1\n  détail\n- [ ] b\n\n- [x] c\nfin\n# Autre\n- [ ] d"
        assertEquals("Liste\n- [ ] b\n\n- [x] c\n- [ ] a\n  - [ ] a1\n  détail\nfin\n# Autre\n- [ ] d", Analyse.tacheAuBas(t, 1))
        for (l in listOf(6, 2, 0, 9, 99)) assertEquals(t, Analyse.tacheAuBas(t, l))
        assertEquals("- [ ] a\n  - [ ] y\n  - [ ] x\n- [ ] b", Analyse.tacheAuBas("- [ ] a\n  - [ ] x\n  - [ ] y\n- [ ] b", 1))
        assertEquals("- [ ] b\n- [ ] a\n", Analyse.tacheAuBas("- [ ] a\n- [ ] b\n", 0))
    }

    @Test
    fun puces_de_toutes_sortes() {
        val t = "Courses\n• lait\n* pain\n1) oeufs\no beurre\n\n- seul\nfin"
        assertEquals(listOf(1 until 5), Analyse.suitesDePuces(t))
        val n = Analyse.pucesEnTaches(t, 1 until 5)
        assertTrue(n.startsWith("Courses\n- [ ] lait\n- [ ] pain\n- [ ] oeufs\n- [ ] beurre\n\n- seul"))
    }

    @Test
    fun pas_de_puces_pour_les_cases() {
        assertTrue(Analyse.suitesDePuces("- [ ] a\n- [ ] b").isEmpty())
        assertTrue(Analyse.suitesDePuces("---\n---").isEmpty())
    }

    @Test
    fun images() {
        assertEquals("ab-12", Analyse.idImage("![capture](calepin:ab-12)"))
        assertEquals(null, Analyse.idImage("![x](https://a.b/c.png)"))
    }

    @Test
    fun tachesQuiContinuent() {
        assertEquals("- [ ] pain", Analyse.continuerTaches("- [ ] lait", "- pain"))
        assertEquals("  - [ ] pain", Analyse.continuerTaches("- [x] lait", "  * pain "))
        assertEquals("- [ ] œufs", Analyse.continuerTaches("- [ ] lait", "• œufs"))
        assertEquals(null, Analyse.continuerTaches("lait", "- pain"))
        assertEquals(null, Analyse.continuerTaches("- [ ] lait", "- "))
        assertEquals(null, Analyse.continuerTaches("- [ ] lait", "---"))
        assertEquals(null, Analyse.continuerTaches("- [ ] lait", "-5 degrés"))
        assertEquals(null, Analyse.continuerTaches("- [ ] lait", "- [ ] pain"))
        assertEquals(null, Analyse.continuerTaches("- [ ] lait", "pain"))
        // Enter at the end of "- pain": converted, cursor at the start of the new line.
        val t = "Courses\n- [ ] lait\n- pain\n"
        assertEquals("Courses\n- [ ] lait\n- [ ] pain\n" to 30, Analyse.apresEntree(t, t.length))
        // Enter in the middle of the text, the rest kept.
        val u = "- [ ] lait\n- pain\nfin"
        assertEquals("- [ ] lait\n- [ ] pain\nfin" to 22, Analyse.apresEntree(u, 18))
        assertEquals(null, Analyse.apresEntree(t, 5))
        assertEquals(null, Analyse.apresEntree("- pain\n", 7))
    }

    @Test
    fun sujets() {
        val t = "Réunion #travail\nbudget\n\nsuite #travail\n\nRecette #cuisine\nfarine"
        assertEquals(2, Analyse.sections(t).size)
        assertEquals(listOf("cuisine"), Analyse.sections(t)[1].tags)
        assertEquals(null, Analyse.suggestionSeparer("juste #un sujet\n\nencore"))
        val u = "Épicerie\n- [ ] lait\n- [ ] pain\n\nSouper de Noël\nRéserver le restaurant, demander à Luc pour le vin.\n\nGarage\nChanger les pneus avant l'hiver."
        assertEquals(listOf("Épicerie", "Souper de Noël", "Garage"), Analyse.sections(u).map { it.titre })
        assertEquals("Souper de Noël\nRéserver le restaurant, demander à Luc pour le vin.", Analyse.texteSection(u, Analyse.sections(u)[1].lignes))
        assertEquals(2, Analyse.sections("Réunion lundi avec Luc sur le budget.\nVacances :\nRéserver le chalet au lac en juillet").size)
        assertEquals(null, Analyse.suggestionSeparer("Le budget de la cuisine dépasse.\n\nRevoir le budget des armoires de cuisine avec Gagnon."))
        assertEquals(null, Analyse.suggestionSeparer("Appeler le garage pour les pneus.\n\nMerci!"))
        assertEquals("a\n\nc", Analyse.sansSection("a\n\nb\nc", 2..2))
        // Markdown headings: one topic per heading.
        assertEquals(2, Analyse.sections("# Interface\nLe thème\n\n# Souper\nRéserver").size)
    }

    @Test
    fun les_ciseaux_sur_une_selection() {
        val t = "Épicerie\n- pain\n\nIdées #cadeaux\nun livre\n"
        val c = Analyse.decouper(t, 2, 4)!!
        assertEquals(3..4, c.lignes)
        assertEquals("Idées #cadeaux", c.titre)
        assertEquals(listOf("cadeaux"), c.tags)
        assertEquals("Épicerie\n- pain", Analyse.sansSection(t, c.lignes))
        assertEquals(null, Analyse.decouper(t, 0, 4))
        assertEquals(null, Analyse.decouper(t, 2, 2))
    }

    @Test
    fun le_bouton_liste() {
        fun texte(t: String, ligne: Int) = Analyse.mettreEnTaches(t, ligne, ligne, false)?.first
        assertEquals("Bonjour\n- [ ] pain\n- [ ] lait", texte("Bonjour\n- pain\n- lait", 0))
        assertEquals(
            "Salut\n\nÉpicerie :\n- [ ] pain\n  - [ ] lait\n- [x] œufs\n#maison\n\nfin",
            texte("Salut\n\nÉpicerie :\npain\n  lait\n- [x] œufs\n#maison\n\nfin", 4),
        )
        assertEquals("- [ ] a1\n- [ ] b1\nc1\n- x\n- y", Analyse.mettreEnTaches("a1\nb1\nc1\n- x\n- y", 0, 1, true)?.first)
        assertEquals("- [ ] " to 0, Analyse.mettreEnTaches("", 0, 0, false))
        assertEquals("Bonjour\n- [ ] " to 1, Analyse.mettreEnTaches("Bonjour\n", 1, 1, false))
        assertEquals(null, texte("+ Paye 2000\n- Loyer 900\n\nTotal = 1 100", 1))
        assertEquals(null, texte("- [ ] pain\n- [ ] lait", 0))
        assertEquals(null, texte("# Titre", 0))
    }

    @Test
    fun boucles() {
        val t = "Chalet\nLuc doit me revenir sur le prix du chalet.\nJe dois rappeler l'assurance pour le toit\nL'assurance couvre la grêle?\n\nJe vais au chalet samedi.\n- [ ] acheter du pain\nJe dois envoyer les photos à Julie ✓\nIl fait beau."
        val l = Analyse.boucles(t)
        assertEquals(listOf(1 to Analyse.Genre.ATTENTE, 2 to Analyse.Genre.PROMESSE, 3 to Analyse.Genre.QUESTION), l.map { it.ligne to it.genre })
        assertEquals("Luc", l[0].personne)
        assertEquals(null, l[1].personne)
        assertEquals("Dana", Analyse.boucles("- I'll send Dana the quote").first().personne)
        assertEquals(emptyList<Analyse.Boucle>(), Analyse.boucles("Pourquoi le loup se gare?\nParce que."))
        val c = Analyse.fermerBoucle(t, 1)
        assertEquals(2, Analyse.boucles(c).size)
        assertEquals(true, Analyse.repondABoucle(l[0], "Luc a confirmé 900 $ pour le chalet"))
        assertEquals(false, Analyse.repondABoucle(l[0], "Julie a confirmé 900 $ pour le chalet"))
        assertEquals(true, Analyse.repondABoucle(l[1], "Appelé l'assurance : le toit est couvert"))
        assertEquals(false, Analyse.repondABoucle(l[1], "Le toit du garage fuit"))
    }
}
