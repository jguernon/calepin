package ca.calepin

import ca.calepin.ui.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PartagesTest {
    @Test fun prioriteProprietaireEtRevocation() {
        val invite = Lien("a", "a", "", "Alice", "Test")
        val recu = Registre(listOf(invite), emptySet())
        val cree = Registre(listOf(invite.copy(key = "b", source = "note")), emptySet())
        val retire = Registre(emptyList(), setOf("a"))
        val ancien = cree.copy(nom = "Alice", date = 1)
        val nouveau = cree.copy(nom = "Émile", date = 100)
        assertEquals(ancien, recu.fusion(ancien))
        assertEquals(nouveau, ancien.fusion(nouveau))
        assertEquals(nouveau, nouveau.fusion(ancien))
        assertEquals(cree, recu.fusion(cree))
        assertEquals(cree, cree.fusion(recu))
        assertEquals(retire, cree.fusion(retire))
        assertEquals(retire, retire.fusion(cree))
    }

    @Test fun invitation() {
        val token = "a".repeat(43)
        assertEquals(token, clePartage("https://calepinnote.net/n/#$token"))
        assertEquals(token, clePartage("calepin://shared/#$token"))
        assertNull(clePartage("https://example.org/n/#$token"))
        assertNull(clePartage("https://calepinnote.net/n/#$token/"))
    }
}
