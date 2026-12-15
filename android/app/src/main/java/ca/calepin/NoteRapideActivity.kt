package ca.calepin

import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.ui.Bouton
import ca.calepin.ui.CalepinTheme
import ca.calepin.ui.P
import ca.calepin.ui.carte

/**
 * A quick note: a small card over the home screen, opened by the + widget.
 * Only « Annuler » throws the text away: leaving any other way keeps it.
 */
class NoteRapideActivity : ComponentActivity() {
    private var texte by mutableStateOf("")

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(statusBarStyle = SystemBarStyle.dark(0), navigationBarStyle = SystemBarStyle.dark(0))
        super.onCreate(savedInstanceState)
        texte = savedInstanceState?.getString(TEXTE).orEmpty()
        Depot.demarrer(this)
        setContent { CalepinTheme { Carte() } }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(TEXTE, texte)
    }

    override fun onStop() {
        super.onStop()
        if (isChangingConfigurations) return
        garder()
        finish()
    }

    private fun garder() {
        if (texte.isBlank()) return
        Depot.noteRapide(texte)
        texte = ""
        Toast.makeText(this, t("Note enregistrée"), Toast.LENGTH_SHORT).show()
    }

    private fun fermer(garde: Boolean) {
        if (garde) garder() else texte = ""
        finish()
    }

    @Composable
    private fun Carte() {
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        BackHandler { fermer(true) }
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null) { fermer(true) }.safeDrawingPadding().padding(20.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier.widthIn(max = 440.dp).fillMaxWidth().carte(20.dp, P.surface)
                    .clickable(remember { MutableInteractionSource() }, null) { focus.requestFocus() }.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(t("Note rapide"), color = P.titre, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                // The text scrolls when the card has no more room.
                Box(Modifier.weight(1f, fill = false).heightIn(min = 96.dp, max = 260.dp).fillMaxWidth()) {
                    if (texte.isEmpty()) {
                        Text(t("Écris… #hashtag pour classer, - pour une liste"), color = P.textePale, fontSize = 16.sp, lineHeight = 23.sp)
                    }
                    BasicTextField(
                        texte, { texte = it },
                        textStyle = TextStyle(color = P.texteFort, fontSize = 16.sp, lineHeight = 23.sp, fontFamily = P.police),
                        cursorBrush = SolidColor(P.accent),
                        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                        modifier = Modifier.fillMaxWidth().focusRequester(focus),
                    )
                }
                Row(Modifier.align(Alignment.End), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bouton(t("Annuler")) { fermer(false) }
                    Bouton(t("Enregistrer"), primaire = true) { fermer(true) }
                }
            }
        }
    }

    private companion object {
        const val TEXTE = "texte"
    }
}
