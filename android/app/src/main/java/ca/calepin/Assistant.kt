package ca.calepin

import org.json.JSONObject

/** Read-only analyses from a paired computer. Decisions stay on this phone. */
data class Suggestion(val texte: String, val genre: String, val echeance: String) {
    val cle get() = Secrets.empreinte(texte)
}

object Assistant {
    const val RAPPEL = 3 * 60 * 60 * 1000L

    fun empreinte(note: Note) = Secrets.empreinte(note.title + "\n" + note.body)

    fun ouvrirPage(coffre: Coffre, blob: String, appareil: String, depuis: Long): JSONObject {
        val page = JSONObject(coffre.ouvrir(blob).toString(Charsets.UTF_8))
        require(page.getString("kind") == "assistant" && page.getString("device") == appareil)
        require(page.getLong("since") == depuis && page.getLong("cursor") >= depuis)
        return page
    }

    fun correspond(note: Note, resultat: JSONObject) =
        !note.deleted && !note.purged && resultat.optString("id") == note.id &&
            resultat.optString("fingerprint") == empreinte(note)

    fun suggestions(note: Note, resultat: JSONObject): List<Suggestion> {
        if (!correspond(note, resultat)) return emptyList()
        val points = resultat.optJSONArray("points") ?: return emptyList()
        return buildList {
            for (k in 0 until points.length()) {
                val point = points.optJSONObject(k) ?: continue
                val texte = point.optString("texte").trim()
                if (texte.isNotEmpty()) add(Suggestion(Secrets.masquer(texte, note.secretsYes),
                    point.optString("genre"), point.optString("echeance")))
            }
        }.distinctBy { it.cle }
    }

    fun visible(etat: String?, maintenant: Long): Boolean =
        etat != "fait" && (etat?.removePrefix("plus_tard:")?.toLongOrNull() ?: 0L) <= maintenant
}
