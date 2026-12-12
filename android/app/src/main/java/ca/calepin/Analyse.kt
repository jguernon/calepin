package ca.calepin

/**
 * Text analysis of a note (port of the desktop's src/analysis.rs): hashtags,
 * word count, checkbox tasks, loose bullet lists that could become tasks.
 *
 * Pure Kotlin (no Android): shared by the UI and unit-tested on the JVM.
 * Ranges are UTF-16 indices into the Kotlin string (the desktop uses bytes).
 */
object Analyse {

    // ------------------------------------------------------------ hashtags

    private fun estCarTag(c: Char) = c.isLetterOrDigit() || c == '_' || c == '-' || c == '/'

    /** Characters after which a `#` starts a word. */
    private const val AVANT_MOT = "([{,;:!?\"'«"

    /** A hashtag found in a text: its range (including `#`) and its name (without `#`). */
    data class Tag(val debut: Int, val fin: Int, val nom: String)

    /**
     * All hashtags of a text. A hashtag is `#` at the start of a word, followed
     * by letters/digits/`_`/`-`/`/`, with at least one letter. Markdown headings
     * (`# Title`), `#123`, `a#b` and URL fragments are not hashtags.
     */
    fun tags(texte: String): List<Tag> {
        val out = ArrayList<Tag>()
        var i = 0
        while (i < texte.length) {
            if (texte[i] == '#') {
                val prev = if (i == 0) null else texte[i - 1]
                val debutMot = prev == null || prev.isWhitespace() || AVANT_MOT.indexOf(prev) >= 0
                if (debutMot) {
                    var j = i + 1
                    while (j < texte.length && estCarTag(texte[j])) j++
                    val len = j - (i + 1)
                    // Trailing separators are punctuation, not part of the tag.
                    val nom = texte.substring(i + 1, j).trimEnd('-', '/', '_')
                    if (nom.isNotEmpty() && nom.any { it.isLetter() }) {
                        out.add(Tag(i, i + 1 + nom.length, nom))
                        i += 1 + len
                        continue
                    }
                }
            }
            i++
        }
        return out
    }

    /** The distinct hashtags of a text, lowercased, sorted. */
    fun hashtags(texte: String): List<String> =
        tags(texte).map { it.nom.lowercase() }.toSortedSet().toList()

    // ------------------------------------------------------------ word counts

    /** Words in a text (runs of characters containing a letter or a digit). */
    fun mots(texte: String): Int =
        texte.split(Regex("\\s+")).count { w -> w.any { it.isLetterOrDigit() } }

    // ------------------------------------------------------------ tasks

    /** A checkbox task: `- [ ] text` or `- [x] text`, [ligne] 0-based. */
    data class Tache(val ligne: Int, val faite: Boolean, val texte: String)

    private fun caseACocher(ligne: String): Pair<Boolean, String>? {
        var t = ligne.trimStart()
        t = when {
            t.startsWith("- ") || t.startsWith("* ") || t.startsWith("+ ") -> t.substring(2)
            else -> return null
        }
        return when {
            t.startsWith("[ ]") -> false to t.substring(3).trim()
            t.startsWith("[x]") || t.startsWith("[X]") -> true to t.substring(3).trim()
            else -> null
        }
    }

    /** Lines like Rust's `str::lines()`: split on \n, a trailing \r dropped, no last empty line. */
    fun lignes(texte: String): List<String> {
        if (texte.isEmpty()) return emptyList()
        val l = texte.split('\n').map { it.removeSuffix("\r") }
        return if (texte.endsWith('\n')) l.dropLast(1) else l
    }

    /** All checkbox tasks of a note, in order. */
    fun taches(texte: String): List<Tache> =
        lignes(texte).mapIndexedNotNull { i, l -> caseACocher(l)?.let { (f, t) -> Tache(i, f, t) } }

    /** Flips the checkbox on [ligne] (unchanged when the line is not a task). */
    fun basculer(texte: String, ligne: Int): String = cocher(texte, ligne, null)

    /** Sets the checkbox on [ligne] to [faite] (or flips it when null). */
    fun cocher(texte: String, ligne: Int, faite: Boolean?): String {
        val morceaux = decoupeInclusive(texte)
        val sb = StringBuilder(texte.length)
        morceaux.forEachIndexed { i, l ->
            val c = if (i == ligne) caseACocher(l.removeSuffix("\n")) else null
            if (c != null) {
                val etait = c.first
                val maintenant = faite ?: !etait
                if (maintenant != etait) {
                    val (de, vers) = if (etait) "[x]" to "[ ]" else "[ ]" to "[x]"
                    sb.append(if (etait && l.contains("[X]")) l.replaceFirst("[X]", vers) else l.replaceFirst(de, vers))
                    return@forEachIndexed
                }
            }
            sb.append(l)
        }
        return sb.toString()
    }

    /** Like Rust's `split_inclusive('\n')`. */
    fun decoupeInclusive(texte: String): List<String> {
        val out = ArrayList<String>()
        var debut = 0
        while (debut < texte.length) {
            val nl = texte.indexOf('\n', debut)
            if (nl < 0) {
                out.add(texte.substring(debut)); break
            }
            out.add(texte.substring(debut, nl + 1))
            debut = nl + 1
        }
        return out
    }

    private val MARQUES = listOf("[]", "☐", "□", "->", "=>", "→", "•", "◦", "▪", "‣", "·", "-", "*", "+", "–", "—", ">")

    /** Loose bullet markers people type: the item text, or null. Checkboxes are not loose bullets. */
    private fun puceLibre(ligne: String): String? {
        val t = ligne.trimStart()
        if (caseACocher(t) != null) return null
        for (m in MARQUES) {
            if (t.startsWith(m)) {
                val r = t.substring(m.length).trimStart()
                if (r.isNotEmpty() && (m != "-" || !r.startsWith('-'))) return r
            }
        }
        // "o item" (letter o used as a bullet)
        if (t.startsWith("o ")) return t.substring(2).trimStart().takeIf { it.isNotEmpty() }
        // "1. item", "1) item", "a) item", "a. item"
        val tete = t.takeWhile { it in '0'..'9' || it in 'a'..'z' || it in 'A'..'Z' }
        if (tete.isNotEmpty() && tete.length <= 3 && (tete.all { it in '0'..'9' } || tete.length == 1)) {
            val r = t.substring(tete.length)
            for (s in listOf(". ", ") ", "- ")) {
                if (r.startsWith(s)) return r.substring(s.length).trimStart().takeIf { it.isNotEmpty() }
            }
        }
        return null
    }

    /** Runs of at least two consecutive loose bullet lines (0-based, end exclusive). */
    fun suitesDePuces(texte: String): List<IntRange> {
        val runs = ArrayList<IntRange>()
        var debut: Int? = null
        val l = lignes(texte)
        for ((i, ligne) in l.withIndex()) {
            val puce = puceLibre(ligne) != null
            val d = debut
            if (puce && d == null) debut = i
            else if (!puce && d != null) {
                if (i - d >= 2) runs.add(d until i)
                debut = null
            }
        }
        debut?.let { if (l.size - it >= 2) runs.add(it until l.size) }
        return runs
    }

    /** Turns the loose bullet lines in [lignes] into `- [ ] item`, keeping the indentation. */
    fun pucesEnTaches(texte: String, lignes: IntRange): String {
        val sb = StringBuilder(texte.length + 16)
        decoupeInclusive(texte).forEachIndexed { i, l ->
            if (i in lignes) {
                val nl = if (l.endsWith('\n')) "\n" else ""
                val corps = l.removeSuffix("\n")
                val item = puceLibre(corps)
                if (item != null) {
                    val retrait = corps.takeWhile { it.isWhitespace() }
                    sb.append("$retrait- [ ] ${item.trimEnd()}$nl")
                    return@forEachIndexed
                }
            }
            sb.append(l)
        }
        return sb.toString()
    }

    /**
     * A list that is already tasks keeps growing as tasks: a line typed right
     * under a checkbox that starts with a simple bullet (-, *, +, •) and has
     * some text becomes `- [ ] text` (same indentation). Called when the line
     * is finished (Enter). Null: leave it. Same as the desktop's continue_tasks.
     */
    fun continuerTaches(precedente: String, ligne: String): String? {
        if (caseACocher(precedente) == null || caseACocher(ligne) != null) return null
        val retrait = ligne.takeWhile { it.isWhitespace() }
        val t = ligne.trimStart()
        val m = listOf("-", "*", "+", "•").firstOrNull { t.startsWith(it) } ?: return null
        val reste = t.substring(m.length)
        // "- item", but not "---" (a rule) nor "-5" (a number).
        if (reste.isEmpty() || !reste[0].isWhitespace()) return null
        val item = reste.trim()
        if (item.isEmpty()) return null
        return "$retrait- [ ] $item"
    }

    /**
     * Applies [continuerTaches] when the edit just finished a line (the
     * character before the cursor is a new line): the value to show instead,
     * cursor kept at the start of the new line, or null.
     */
    fun apresEntree(texte: String, curseur: Int): Pair<String, Int>? {
        if (curseur <= 0 || curseur > texte.length || texte[curseur - 1] != '\n') return null
        val fin = curseur - 1
        val debut = texte.lastIndexOf('\n', fin - 1).let { if (fin == 0) -1 else it } + 1
        if (debut == 0) return null
        val debutPrec = texte.lastIndexOf('\n', debut - 2) + 1
        val nouvelle = continuerTaches(texte.substring(debutPrec, debut - 1), texte.substring(debut, fin)) ?: return null
        val t = texte.substring(0, debut) + nouvelle + texte.substring(fin)
        return t to (curseur - (fin - debut) + nouvelle.length)
    }

    // ------------------------------------------------------------ titles

    private fun titreCourt(texte: String): String {
        val premiere = lignes(texte).map { it.trim() }.firstOrNull { it.isNotEmpty() } ?: ""
        val p = premiere.trimStart('#', '-', '*', ' ')
        val n = p.codePointCount(0, p.length)
        return if (n > 48) p.substring(0, p.offsetByCodePoints(0, 48)) + "…" else p
    }

    /** The title of a note: its explicit title, else its first non-empty line. */
    fun titreAffiche(titre: String, corps: String): String =
        if (titre.isNotBlank()) titre.trim() else titreCourt(corps)

    /** The image id of a `![…](calepin:<id>)` line. */
    fun idImage(ligne: String): String? {
        val t = ligne.trim()
        if (!t.startsWith("![")) return null
        val rest = t.substring(2)
        val close = rest.indexOf("](calepin:")
        if (close < 0) return null
        val apres = rest.substring(close + "](calepin:".length)
        if (!apres.endsWith(")")) return null
        val id = apres.dropLast(1)
        return id.takeIf { s -> s.isNotEmpty() && s.all { it.isDigit() || it in 'a'..'f' || it in 'A'..'F' || it == '-' } }
    }
}
