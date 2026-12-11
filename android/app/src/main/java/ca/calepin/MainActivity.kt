package ca.calepin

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
        setContent { CalepinTheme { App() } }
    }

    override fun onResume() {
        super.onResume()
        // Back in front: pull from the others now.
        Synchro.maintenant()
    }
}
