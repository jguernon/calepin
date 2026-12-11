package ca.calepin

import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/**
 * The sync code ↔ keys derivation must match the desktop's src/sync.rs
 * exactly. The reference values come from the desktop's `Vault` code run
 * on the fixed secret 01 02 … 0f (.cache/verif-rust, `cargo run`).
 */
class CoffreTest {
    private val secret = ByteArray(15) { (it + 1).toByte() }

    @Test
    fun derivation_identique_au_bureau() {
        val v = Coffre(secret)
        assertEquals("0410-6105-0R3G-G28A-1C60-T3GF", v.code())
        assertEquals("942fed89fbcd6f59b5fb7b83a02e1ab9", v.idCoffre())
        assertEquals("2b2d08846868f849f13fa578", v.idBalise())
        // A blob sealed by the desktop (fixed nonce 09 × 12) opens here.
        assertEquals("allo", String(v.ouvrir("CQkJCQkJCQkJCQkJ1QWZ3mExpR56kH7neo0DXn0xjww="), Charsets.UTF_8))
    }

    @Test
    fun charge_utile_du_bureau() {
        // A note payload sealed by the desktop, read with the same serde field names.
        val blob = "BwcHBwcHBwcHBwcHEfsQFOXV+EgzEfeCPM6l54wRcQnlKT2Xf3S6VPyiy0MjKaqrTLHU6u541ejKYGfgyb9ng3JXTwJBMN8a5hoir/JYe1ew1BBY1Rws1HQ7vZKfAnMwAKrZjABQngMauxKD8xV4iYoxsWRiPQ4OD/P6AnegSOZ3RkbFbGSsiQHXqpBxKJqJvan8jjs9skecyevcKoTFb2hudyvULbB3LoNUSzcBV3gInaN5PZUy1yCeoH3IFz4G4DmeS75XS9aI/wA8elm880FAAVXW0EPkanMBLAoQnr/U4yE+ZdthWAhgLUv0mGvzezf7ZAEMbgFEkb0Iy3a3YknXcfVE4EtKxO+NmbNLzDe/ukwfcKpFOJsK"
        val p = JSONObject(String(Coffre(secret).ouvrir(blob), Charsets.UTF_8))
        assertEquals("note", p.getString("kind"))
        val n = Json.note(p.getJSONObject("note"))
        assertEquals(
            Note(
                "n1", "Bonjour", "de A #test\n- [ ] lait", "Perso", 1765400000000, 1765400000123,
                pinned = true, secretsYes = listOf("0123456789abcdef"),
            ),
            n,
        )
        // And what we send, the desktop reads (checked by .cache/verif-rust with this blob).
        val aller = JSONObject().put("kind", "note").put("note", Json.note(n)).toString()
        val scelle = Coffre(secret).sceller(aller.toByteArray(Charsets.UTF_8))
        System.getenv("CALEPIN_BLOB_KOTLIN")?.let { File(it).writeText(scelle) }
        assertEquals(aller, String(Coffre(secret).ouvrir(scelle), Charsets.UTF_8))
    }

    /** The desktop's `code_roundtrip_and_crypto` test, ported. */
    @Test
    fun code_aller_retour_et_chiffrement() {
        val v = Coffre.generer()
        val code = v.code()
        val w = Coffre.lire(code.lowercase().replace('0', 'o'))
        assertArrayEquals(v.secret, w.secret)
        assertArrayEquals(v.secret, Coffre.lire("$code@old.relay").secret)
        assertEquals(v.idCoffre(), w.idCoffre())
        val blob = v.sceller("allo".toByteArray())
        assertEquals("allo", String(w.ouvrir(blob)))
        try {
            Coffre.generer().ouvrir(blob)
            fail("a wrong code must not open a blob")
        } catch (_: Exception) {
        }
        try {
            Coffre.lire("ABC")
            fail("a short code must be refused")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("24"))
        }
        assertEquals("http://laptop.ts.net:47910", Coffre.url("laptop.ts.net"))
        assertEquals("http://10.0.0.2:47911", Coffre.url("10.0.0.2:47911"))
    }
}
