package ca.calepin.ui

import ca.calepin.Coffre
import org.json.JSONArray
import org.json.JSONObject

/** Independent of note revisions. Revocations are final and owner keys outrank guest links. */
internal data class Registre(val liens: List<Lien>, val retires: Set<String>,
    val nom: String = "", val date: Long = 0) {
    fun fusion(autre: Registre): Registre {
        val morts = retires + autre.retires
        val actifs = liens.associateByTo(linkedMapOf()) { it.invite }
        for (l in autre.liens) {
            val ancien = actifs[l.invite]
            if (ancien == null || (ancien.key == ancien.invite && l.key != l.invite) || (ancien.source.isEmpty() && l.source.isNotEmpty())) actifs[l.invite] = l
        }
        val profil = if (autre.date > date || (autre.date == date && autre.nom > nom)) autre else this
        return profil.copy(liens = actifs.values.filterNot { it.invite in morts }, retires = morts)
    }

    fun tableau() = JSONArray().apply { liens.forEach { put(it.json()) } }

    fun sceller(c: Coffre) = c.sceller(JSONObject().put("kind", "shares-v1")
        .put("name", nom).put("named", date).put("links", tableau()).put("revoked", JSONArray(retires.toList())).toString().toByteArray())

    companion object {
        private val cle = Regex("[a-zA-Z0-9_-]{43}")
        fun ouvrir(c: Coffre, blob: String): Registre {
            val o = JSONObject(String(c.ouvrir(blob), Charsets.UTF_8))
            require(o.getString("kind") == "shares-v1")
            val a = o.getJSONArray("links")
            val r = o.getJSONArray("revoked")
            val liens = List(a.length()) { Lien.lire(a.getJSONObject(it)) }
            val retires = List(r.length()) { r.getString(it) }.toSet()
            require(retires.all { cle.matches(it) } && liens.all {
                cle.matches(it.invite) && cle.matches(it.key) && (it.source.isEmpty() || it.key != it.invite)
            })
            val nom = o.optString("name", "")
            val date = o.optLong("named", 0)
            return if (date > 0 && nom.codePointCount(0, nom.length) <= 40 && nom.none { it.isISOControl() })
                Registre(liens, retires, nom, date) else Registre(liens, retires)
        }
    }
}
