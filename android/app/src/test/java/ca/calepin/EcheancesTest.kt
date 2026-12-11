package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDate

/** The desktop's src/remember.rs date tests, ported. */
class EcheancesTest {
    private val auj = LocalDate.of(2026, 12, 11) // a Friday

    @Test
    fun dates_dans_le_texte() {
        assertEquals("2026-12-12T17:00", Echeances.dansTexte("Appeler Marie demain 17h", auj))
        assertEquals("2026-12-14", Echeances.dansTexte("payer le loyer lundi", auj))
        assertEquals("2026-12-15", Echeances.dansTexte("rapport pour le 15 décembre", auj))
        assertEquals("2027-01-03T09:30", Echeances.dansTexte("dentiste 3 janv à 9h30", auj))
        assertEquals("2027-02-01", Echeances.dansTexte("renouveler 2027-02-01", auj))
        assertEquals("2026-12-24", Echeances.dansTexte("party 24/12", auj))
        assertEquals("2026-12-11T15:00", Echeances.dansTexte("meeting friday 3pm", auj))
        assertEquals(null, Echeances.dansTexte("acheter du lait", auj))
        assertEquals(null, Echeances.dansTexte("j'ai 15 ans", auj))
    }

    @Test
    fun en_retard() {
        val midi = LocalDate.of(2026, 12, 2).atTime(12, 0)
        assertFalse(Echeances.enRetard("2026-12-02", midi))
        assertTrue(Echeances.enRetard("2026-12-02T11:00", midi))
        assertTrue(Echeances.enRetard("2026-12-01", midi))
        assertFalse(Echeances.enRetard("", midi))
    }

    @Test
    fun libelles() {
        assertEquals("📅 demain 17 h", Echeances.libelle("2026-12-12T17:00", auj, false))
        assertEquals("📅 tomorrow 5 PM", Echeances.libelle("2026-12-12T17:00", auj, true))
        assertEquals("📅 15 décembre", Echeances.libelle("2026-12-15", auj, false))
        assertEquals("📅 1er janvier 2027", Echeances.libelle("2027-01-01", auj, false))
        assertEquals("📅 Jan 3, 2027 9:30 AM", Echeances.libelle("2027-01-03T09:30", auj, true))
    }
}
