package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ArchiveTest {
    @Test fun delaiEtSynchro() {
        val n = Note.nouvelle("Épicerie", "- [x] Pain").copy(archive = "done").actualiserArchive(10)
        assertTrue(suggererArchive(n.title, n.body))
        val recu = Json.note(Json.note(n)).actualiserArchive(20)
        assertFalse(recu.archivee(86_400_009))
        assertTrue(recu.archivee(86_400_010))
        assertTrue(recu.copy(body = "- [ ] Pain").actualiserArchive(86_400_011).archivee(86_400_011))
        val ouverte = recu.copy(body = "- [ ] Pain").actualiserArchive(30)
        assertEquals("done", ouverte.archive)
        val manuelle = ouverte.copy(archive = "at:40").actualiserArchive(35)
        assertTrue(manuelle.archivee(40))
        assertEquals("off", manuelle.copy(deleted = true).actualiserArchive(50).archive)
    }
}
