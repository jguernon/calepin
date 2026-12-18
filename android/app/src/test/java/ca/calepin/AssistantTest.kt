package ca.calepin

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class AssistantTest {
    @Test fun pageChiffreeEtContenuCourant() {
        val n = Note.nouvelle("Titre", "Un petit rappel")
        val item = JSONObject().put("id", n.id).put("fingerprint", Assistant.empreinte(n))
            .put("points", org.json.JSONArray("""[{"texte":"Appeler","genre":"suivi","echeance":"2026-12-21"}]"""))
        val c = Coffre.generer()
        val page = JSONObject().put("kind","assistant").put("device","pc").put("since",0).put("cursor",20)
            .put("items", org.json.JSONArray().put(item))
        val blob = c.sceller(page.toString().toByteArray())
        val recu = Assistant.ouvrirPage(c, blob, "pc", 0).getJSONArray("items").getJSONObject(0)
        assertEquals("Appeler", Assistant.suggestions(n, recu).single().texte)
        assertTrue(Assistant.suggestions(n.copy(body = "Changé"), recu).isEmpty())
        assertTrue(Assistant.suggestions(n.copy(deleted = true), recu).isEmpty())
        assertTrue(runCatching { Assistant.ouvrirPage(c, blob, "autre", 0) }.isFailure)
        assertTrue(runCatching { Assistant.ouvrirPage(c, blob, "pc", 30) }.isFailure)
        assertTrue(runCatching { Assistant.ouvrirPage(Coffre.generer(), blob, "pc", 0) }.isFailure)
    }

    @Test fun faitEtPlusTard() {
        assertTrue(Assistant.visible(null, 10))
        assertFalse(Assistant.visible("fait", 10))
        assertFalse(Assistant.visible("plus_tard:15", 10))
        assertTrue(Assistant.visible("plus_tard:15", 15))
    }
}
