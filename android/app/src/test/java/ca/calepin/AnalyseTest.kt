package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The desktop's src/analysis.rs tests, ported. */
class AnalyseTest {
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
}
