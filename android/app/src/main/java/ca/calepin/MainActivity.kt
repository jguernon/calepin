package ca.calepin

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import ca.calepin.ui.App
import ca.calepin.ui.CalepinTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(0),
            navigationBarStyle = SystemBarStyle.dark(0),
        )
        super.onCreate(savedInstanceState)
        Depot.demarrer(this)
        ca.calepin.ui.Partages.charger(this)
        if (savedInstanceState == null) aller(intent)
        setContent { CalepinTheme { App() } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        aller(intent)
    }

    /** From a widget: the note or the screen it asks for. */
    private fun aller(i: Intent) {
        if (i.action == Intent.ACTION_VIEW) {
            ca.calepin.ui.Partages.ouvrir(i.dataString.orEmpty())
            return
        }
        val note = i.getStringExtra(NOTE)
        val ecran = i.getStringExtra(ECRAN)
        if (note == null && ecran == null) return
        Depot.tiroir = false
        if (note != null) {
            Depot.ouvrir(note)
            return
        }
        Depot.ouverte = null
        if (ecran == BOUCLES) {
            Depot.vue = Vue.BOUCLES
        } else {
            Depot.vue = Vue.NOTES
            Depot.onglet = Onglet.ECHEANCES
        }
    }

    companion object {
        const val NOTE = "ca.calepin.NOTE"
        const val ECRAN = "ca.calepin.ECRAN"
        const val BOUCLES = "boucles"
        const val ECHEANCES = "echeances"
    }

    override fun onResume() {
        super.onResume()
        // Back in front: pull from the others now.
        Synchro.maintenant()
    }
}
