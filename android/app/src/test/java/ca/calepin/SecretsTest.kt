package ca.calepin

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The desktop's src/secrets.rs tests, ported. */
class SecretsTest {
    @Test
    fun mot_de_passe_et_utilisateur_etiquetes() {
        val t = "Banque\nUtilisateur : marie.tremblay\nMot de passe: hunter2\n"
        val c = Secrets.detecter(t)
        assertEquals(2, c.size)
        assertEquals(Secrets.Genre.UTILISATEUR, c[0].genre)
        assertEquals("marie.tremblay", c[0].valeur)
        assertEquals(Secrets.Genre.MOT_DE_PASSE, c[1].genre)
        assertEquals("hunter2", t.substring(c[1].debut, c[1].fin))
    }

    @Test
    fun sans_etiquette() {
        val c = Secrets.detecter("wifi Tr0ub4dor&3 et moi@exemple.ca, le 2024-01-02 à 10:30 #tag-2024")
        assertEquals(
            listOf(Secrets.Genre.MOT_DE_PASSE to "Tr0ub4dor&3", Secrets.Genre.COURRIEL to "moi@exemple.ca"),
            c.map { it.genre to it.valeur },
        )
    }

    @Test
    fun mots_ordinaires() {
        assertTrue(Secrets.detecter("Saint-Jean-Baptiste et l'Île-d'Orléans, version 1.2.3").isEmpty())
    }

    @Test
    fun courriel_de_connexion() {
        assertEquals(Secrets.Genre.COURRIEL, Secrets.detecter("login = a@b.co")[0].genre)
    }

    @Test
    fun etiquette_code() {
        val c = Secrets.detecter("CODE : 4821")
        assertEquals(Secrets.Genre.MOT_DE_PASSE, c[0].genre)
        assertEquals("4821", c[0].valeur)
    }

    @Test
    fun empreinte_du_bureau() {
        // SHA-256("hunter2"), first 8 bytes: same fingerprint as the desktop's.
        assertEquals("f52fbd32b2b3b86f", Secrets.empreinte("hunter2"))
    }
}
