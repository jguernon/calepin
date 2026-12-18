package ca.calepin.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import ca.calepin.Assistant
import ca.calepin.Depot
import ca.calepin.Langue
import ca.calepin.Note
import ca.calepin.Synchro
import ca.calepin.t
import kotlinx.coroutines.delay

private fun libelle(fr: String, en: String) = if (Langue.anglais) en else fr

@Composable
internal fun RaccourciAssistant(note: Note, edition: Edition, ouvert: Boolean, ouvrir: (Boolean) -> Unit) {
    val resultat = remember(note.id, Depot.version) { Depot.m.analyse(note.id) }
    val aJour = edition.titre == note.title && edition.corps.text == note.body
    val points = remember(note, resultat, aJour) {
        if (resultat != null && aJour) Assistant.suggestions(note, resultat) else emptyList()
    }
    var revision by remember(note.id) { mutableIntStateOf(0) }
    fun cle(id: String) = "ai_mark:${note.id}:$id"
    val etats = remember(points, note.id, revision) { points.associate { it.cle to Depot.m.meta(cle(it.cle)) } }
    val maintenant = System.currentTimeMillis()
    val visibles = points.filter { Assistant.visible(etats[it.cle], maintenant) }
    LaunchedEffect(etats) {
        val rappel = etats.values.mapNotNull { it?.substringAfter("plus_tard:", "")?.toLongOrNull() }
            .filter { it > maintenant }.minOrNull() ?: return@LaunchedEffect
        delay(rappel - maintenant)
        revision++
    }
    val titre = libelle("À retenir", "Worth remembering")
    if (visibles.isNotEmpty()) {
        IconeBouton(Icones.etincelles, "$titre (${visibles.size})", P.accent, taille = 23.dp) { ouvrir(true) }
    }
    if (!ouvert) return
    AlertDialog(
        onDismissRequest = { ouvrir(false) },
        containerColor = P.menu,
        icon = { Icon(Icones.etincelles, null, tint = P.accent) },
        title = { Text(titre, color = P.texteFort) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (visibles.isEmpty()) {
                    Text(if (resultat == null || !aJour)
                        libelle("Ouvre cette note sur ton ordinateur avec l’assistant activé, puis synchronise les deux appareils.",
                            "Open this note on your computer with the assistant enabled, then sync both devices.")
                    else libelle("Rien à afficher pour le moment.", "Nothing to show right now."), color = P.texte)
                }
                for (point in visibles) {
                    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                        val genre = when (point.genre) {
                            "rendez_vous" -> libelle("Rendez-vous", "Appointment")
                            "suivi" -> libelle("Suivi", "Follow-up")
                            "a_faire" -> libelle("À faire", "To do")
                            else -> titre
                        }
                        Text(genre, color = P.accent, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                        Text(point.texte, color = P.texteFort, fontSize = 16.sp)
                        if (point.echeance.isNotBlank()) PuceEcheance(point.echeance)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Bouton(libelle("Fait", "Done"), primaire = true) {
                                Depot.m.ecrireMeta(cle(point.cle), "fait")
                                revision++
                            }
                            Bouton(libelle("Plus tard (3 h)", "Later (3 h)")) {
                                Depot.m.ecrireMeta(cle(point.cle), "plus_tard:${System.currentTimeMillis() + Assistant.RAPPEL}")
                                revision++
                            }
                        }
                    }
                }
            }
        },
        dismissButton = {
            if (resultat == null) TextButton(onClick = { Synchro.maintenant() }) {
                Text(libelle("Synchroniser", "Sync"), color = P.accent)
            }
        },
        confirmButton = { TextButton(onClick = { ouvrir(false) }) { Text(t("Fermer"), color = P.accent) } },
    )
}
