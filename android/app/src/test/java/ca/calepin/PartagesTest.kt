package ca.calepin

import ca.calepin.ui.clePartage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PartagesTest {
    @Test fun invitation() {
        val token = "a".repeat(43)
        assertEquals(token, clePartage("https://calepinnote.net/n/#$token"))
        assertEquals(token, clePartage("calepin://shared/#$token"))
        assertNull(clePartage("https://example.org/n/#$token"))
        assertNull(clePartage("https://calepinnote.net/n/#$token/"))
    }
}
