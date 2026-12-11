package ca.calepin

import java.security.MessageDigest

/**
 * Credentials inside notes (port of the desktop's src/secrets.rs): things
 * that look like passwords (the user is asked to confirm, then they are
 * hidden), usernames and email addresses (shown with a copy button).
 *
 * Only fingerprints of the user's answers are stored with the note
 * ([empreinte]), never a second copy of the secret.
 * Ranges are UTF-16 indices into the Kotlin string.
 */
object Secrets {

    enum class Genre { MOT_DE_PASSE, UTILISATEUR, COURRIEL }

    data class Identifiant(val debut: Int, val fin: Int, val valeur: String, val genre: Genre, val etiquete: Boolean)

    private val ETIQUETTES_MDP = listOf(
        "mot de passe", "mot-de-passe", "motdepasse", "password", "passwd", "passcode", "pwd", "mdp", "pass", "pw",
        "nip", "pin", "secret", "token", "jeton", "clé", "key", "code", "code d'accès", "code d’accès", "access code",
        "code secret", "passphrase", "phrase de passe",
    )
    private val ETIQUETTES_UTIL = listOf(
        "username", "user name", "utilisateur", "nom d'utilisateur", "nom d’utilisateur", "usager", "identifiant",
        "login", "user", "compte", "account", "id", "user id", "no client", "numéro de client", "client",
    )

    /** A short, stable fingerprint of a value (SHA-256, hex, 16 chars): same as the desktop's. */
    fun empreinte(valeur: String): String {
        val d = MessageDigest.getInstance("SHA-256").digest(valeur.toByteArray(Charsets.UTF_8))
        return d.take(8).joinToString("") { "%02x".format(it.toInt() and 0xff) }
    }

    private fun octets(s: String) = s.toByteArray(Charsets.UTF_8).size

    fun estCourriel(t: String): Boolean {
        val at = t.indexOf('@')
        if (at < 0) return false
        val user = t.substring(0, at)
        val domaine = t.substring(at + 1)
        return user.isNotEmpty() && !domaine.startsWith('.') && domaine.contains('.') && !domaine.endsWith('.') &&
            t.all { it.isLetterOrDigit() || "@._%+-".indexOf(it) >= 0 }
    }

    private fun classes(t: String): Int {
        val bas = t.any { it.isLowerCase() }
        val haut = t.any { it.isUpperCase() }
        val chiffre = t.any { it in '0'..'9' }
        val symbole = t.any { !it.isLetterOrDigit() }
        return listOf(bas, haut, chiffre, symbole).count { it }
    }

    /** Whether an unlabeled token looks like a password. */
    private fun ressembleMotDePasse(t: String): Boolean {
        val n = t.codePointCount(0, t.length)
        if (n !in 8..64 || t.contains("://") || t.startsWith('#') || t.startsWith('/') || t.startsWith('~')) return false
        if (estCourriel(t) || t.startsWith("calepin:") || t.startsWith("![") || t.startsWith("[")) return false
        // Dates, times, phone numbers, version numbers, amounts.
        if (t.all { it in '0'..'9' || "-./:,()+$€ ".indexOf(it) >= 0 }) return false
        val c = classes(t)
        val chiffres = t.count { it in '0'..'9' }
        return c >= 3 && chiffres >= 1 || (c == 2 && n >= 12 && chiffres >= 2 && t.any { it.isLetter() })
    }

    /** Trims punctuation around a token: the inner [start, end) offsets. */
    private fun rogner(tok: String): Pair<Int, Int> {
        val debut = tok.length - tok.trimStart('(', '"', '\'', '«', '[', '<').length
        val interieur = tok.substring(debut)
        val fin = debut + interieur.trimEnd('.', ',', ';', ')', '"', '\'', '»', ']', '>', ':').length
        return debut to maxOf(fin, debut)
    }

    /** The label before a value on a line ("Mot de passe : xyz"), and where the value starts. */
    private fun etiquette(ligne: String): Pair<Genre, Int>? {
        val bas = ligne.lowercase()
        val sep = bas.indexOfFirst { it == ':' || it == '=' }
        if (sep < 0) return null
        val label = bas.substring(0, sep).trim().trimStart('-', '*', '•', ' ').trim()
        // Offsets must match `ligne`: only when lowercasing kept the lengths.
        if (octets(label) > 24 || bas.length != ligne.length || octets(bas) != octets(ligne)) return null
        val genre = when {
            ETIQUETTES_MDP.any { label == it || label.endsWith(" $it") } -> Genre.MOT_DE_PASSE
            ETIQUETTES_UTIL.any { label == it || label.endsWith(" $it") } -> Genre.UTILISATEUR
            else -> return null
        }
        val reste = ligne.substring(sep + 1)
        val saut = reste.length - reste.trimStart().length
        return genre to sep + 1 + saut
    }

    /** All credentials found in a note. */
    fun detecter(texte: String): List<Identifiant> {
        val out = ArrayList<Identifiant>()
        var debutLigne = 0
        for (ligne in Analyse.decoupeInclusive(texte)) {
            val corps = ligne.trimEnd('\n', '\r')
            var etiquetee: IntRange? = null
            etiquette(corps)?.let { (genre, at) ->
                val v = corps.substring(at)
                val len = v.indexOfFirst { it.isWhitespace() }.let { if (it < 0) v.length else it }
                val (s, e) = rogner(v.substring(0, len))
                if (e > s) {
                    val valeur = v.substring(s, e)
                    val g = if (estCourriel(valeur)) Genre.COURRIEL else genre
                    val d = debutLigne + at + s
                    etiquetee = d until debutLigne + at + e
                    out.add(Identifiant(d, debutLigne + at + e, valeur, g, true))
                }
            }
            // Tokens split on each whitespace character (like Rust's split(char::is_whitespace)).
            var pos = 0
            var i = 0
            while (i <= corps.length) {
                if (i == corps.length || corps[i].isWhitespace()) {
                    val tok = corps.substring(pos, i)
                    val debutTok = pos
                    pos = i + 1
                    if (tok.isNotEmpty()) {
                        val (s, e) = rogner(tok)
                        if (e > s) {
                            val valeur = tok.substring(s, e)
                            val d = debutLigne + debutTok + s
                            val f = debutLigne + debutTok + e
                            val chevauche = etiquetee?.let { it.first < f && d < it.last + 1 } ?: false
                            if (!chevauche) {
                                if (estCourriel(valeur)) out.add(Identifiant(d, f, valeur, Genre.COURRIEL, false))
                                else if (ressembleMotDePasse(valeur)) out.add(Identifiant(d, f, valeur, Genre.MOT_DE_PASSE, false))
                            }
                        }
                    }
                }
                i++
            }
            debutLigne += ligne.length
        }
        return out
    }

    /** The note's body with its confirmed passwords replaced by dots (previews). */
    fun masquer(corps: String, oui: List<String>): String {
        val sb = StringBuilder(corps)
        detecter(corps).filter { it.genre == Genre.MOT_DE_PASSE && empreinte(it.valeur) in oui }
            .sortedByDescending { it.debut }
            .forEach { sb.replace(it.debut, it.fin, "••••••••") }
        return sb.toString()
    }
}
