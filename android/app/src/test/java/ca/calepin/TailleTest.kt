package ca.calepin

import androidx.compose.ui.unit.sp
import ca.calepin.ui.TailleTexte
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TailleTest {
    @Test
    fun tailles() {
        assertEquals(25.sp, TailleTexte.ligne(16))
        assertEquals(22, TailleTexte.lire("22"))
        assertEquals(TailleTexte.MAX, TailleTexte.lire("900"))
        assertNull(TailleTexte.lire(""))
        assertNull(TailleTexte.lire(null))
    }
}
