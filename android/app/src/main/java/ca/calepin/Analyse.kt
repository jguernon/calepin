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

    /** The list's preview (the desktop's `preview_line`): the first line of real text,
     *  not the title again, not a task, a picture, a rule or a line of hashtags only. */
    fun apercuLigne(titreAffiche: String, corps: String): String {
        fun norme(t: String) = t.trimStart('#', '-', '*', ' ').trim().trimEnd('…').lowercase()
        val tete = norme(titreAffiche)
        for (l in lignes(corps)) {
            val t = l.trim()
            if (t.isEmpty() || caseACocher(l) != null) continue
            if (t.startsWith("![") && t.contains("](calepin:")) continue
            if (t.all { it in "-_=*\u2063" }) continue
            val n = norme(t)
            if (n.isEmpty() || (tete.isNotEmpty() && (n == tete || n.startsWith(tete) && tete.length >= 40))) continue
            if (t.split(Regex("\\s+")).all { it.startsWith("#") && it.length > 1 }) continue
            return t.trimStart('#', ' ').take(140)
        }
        return ""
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

    /** Sends the task on [ligne], with what is indented under it, below the last task of its
     *  list: same section, same level (the desktop's `task_to_bottom`). Unchanged when already there. */
    fun tacheAuBas(texte: String, ligne: Int): String {
        val l = texte.split('\n')
        fun retrait(s: String) = s.length - s.trimStart().length
        fun tache(s: String) = caseACocher(s.removeSuffix("\r")) != null
        if (ligne !in l.indices || !tache(l[ligne])) return texte
        val sien = retrait(l[ligne])
        fun finBloc(de: Int) = (de + 1..l.lastIndex).firstOrNull { l[it].isBlank() || retrait(l[it]) <= sien } ?: l.size
        val fin = finBloc(ligne)
        var j = fin
        var cible = -1
        while (j < l.size) {
            val s = l[j]
            if (titreMd(s) != null || s.trim() == "---" || (s.isNotBlank() && retrait(s) < sien)) break
            if (retrait(s) == sien && tache(s)) {
                j = finBloc(j)
                cible = j
            } else j++
        }
        if (cible < 0) return texte
        return (l.subList(0, ligne) + l.subList(fin, cible) + l.subList(ligne, fin) + l.subList(cible, l.size)).joinToString("\n")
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
     * The list button: lines turned into `- [ ] item` tasks (the desktop's `make_tasks`). The [choisi]
     * lines ([premiere] to [derniere]); otherwise the note's loose bullets; otherwise the paragraph at
     * [premiere], or a first checkbox on that empty line. Returns the text, and the line of that new
     * checkbox. Null: nothing to turn.
     */
    fun mettreEnTaches(texte: String, premiere: Int, derniere: Int, choisi: Boolean): Pair<String, Int?>? {
        val l = texte.split('\n').toMutableList()
        fun arret(s: String) = s.isBlank() || titreMd(s) != null || (s.trim().length >= 3 && s.trim().all { it == '-' }) || Totaux.estTotal(s)
        fun item(i: Int): String? {
            val s = l.getOrNull(i) ?: return null
            val t = s.trim()
            // « - 20 » in a total is a minus; « Épicerie : » is the list's title.
            val signe = t.isNotEmpty() && t[0] in "-+−–" && Totaux.compte(texte, i)
            if (arret(s) || caseACocher(s) != null || t.startsWith("![") || t.endsWith(':') || signe) return null
            if (t.split(Regex("\\s+")).all { it.startsWith("#") && it.length > 1 }) return null
            return (puceLibre(s) ?: t).trimEnd()
        }
        fun prendre(r: IntRange) = r.mapNotNull { i -> item(i)?.let { i to it } }
        var trouves = if (choisi) prendre(premiere..derniere) else suitesDePuces(texte).flatMap(::prendre)
        if (!choisi && trouves.isEmpty()) {
            if ((l.getOrNull(premiere) ?: return null).isBlank()) {
                l[premiere] = "- [ ] "
                return l.joinToString("\n") to premiere
            }
            val haut = (premiere - 1 downTo 0).firstOrNull { arret(l[it]) }?.plus(1) ?: 0
            val bas = (premiere + 1 until l.size).firstOrNull { arret(l[it]) } ?: l.size
            trouves = prendre(haut until bas)
        }
        if (trouves.isEmpty()) return null
        for ((i, t) in trouves) l[i] = l[i].takeWhile { it.isWhitespace() } + "- [ ] " + t
        return l.joinToString("\n") to null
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

    // ------------------------------------------------------------ topics (the desktop's sections)

    /** A topic of a note: its title, its lines ([lignes], 0-based, end excluded), its hashtags. */
    data class Section(val titre: String, val lignes: IntRange, val tags: List<String>, val mots: Int)

    private fun titreMd(ligne: String): String? {
        val t = ligne.trimStart()
        val n = t.takeWhile { it == '#' }.length
        return if (n in 1..6 && t.length > n && t[n] == ' ') t.substring(n).trim() else null
    }

    private val VIDES = setOf(
        "alors", "aussi", "autre", "avec", "avoir", "bien", "cela", "cette", "comme", "dans", "demain", "depuis", "donc", "elle", "elles",
        "encore", "entre", "être", "faire", "fait", "faut", "leur", "leurs", "mais", "même", "moins", "nous", "notre", "pour", "plus",
        "quand", "quel", "quelle", "sans", "sont", "sous", "tous", "tout", "toute", "très", "vers", "votre", "vous", "était", "aujourd",
        "about", "after", "also", "before", "been", "from", "have", "into", "just", "like", "more", "only", "over", "should", "some",
        "than", "that", "their", "them", "then", "there", "these", "they", "this", "today", "tomorrow", "very", "were", "what", "when",
        "will", "with", "would", "your",
    )

    /** The content words, roughly stemmed (lower case, 6 letters, no plural s/x). */
    private fun racines(texte: String): Set<String> {
        val out = HashSet<String>()
        for (w0 in texte.split(Regex("[^\\p{L}\\p{N}]+"))) {
            val w = w0.lowercase()
            if (w.codePointCount(0, w.length) < 4 || w.all { it in '0'..'9' } || w in VIDES) continue
            out.add(w.trimEnd('s', 'x').take(6))
        }
        return out
    }

    /** A line that reads as the title of what follows ("Souper de Noël", "Épicerie :"). */
    private fun ligneTitre(ligne: String): Boolean {
        val t = ligne.trim()
        if (t.isEmpty()) return false
        if (titreMd(t) != null) return true
        if (caseACocher(t) != null || puceLibre(t) != null || t.startsWith("#")) return false
        val mots = t.split(Regex("\\s+")).count { it.isNotEmpty() }
        return mots <= 6 && t.codePointCount(0, t.length) <= 50 && t.last() !in ".!?,;"
    }

    private fun titreDeBloc(texte: String): String {
        val l = lignes(texte).map { it.trim() }.firstOrNull { it.isNotEmpty() } ?: ""
        val p = l.trimStart('#', '-', '*', ' ')
        return if (p.codePointCount(0, p.length) > 48) p.take(48) + "…" else p
    }

    /** The topics of a note: same rules as the desktop's `analysis::sections`. */
    fun sections(texte: String): List<Section> {
        val ls = lignes(texte)
        var bornes = ls.indices.filter { titreMd(ls[it]) != null }.toMutableList()
        val parTitres = bornes.size >= 2
        if (!parTitres) {
            bornes = mutableListOf()
            var dansBloc = false
            for ((i, l) in ls.withIndex()) {
                val vide = l.isBlank()
                val ouvre = !vide && dansBloc && (titreMd(l) != null || (l.trimEnd().endsWith(':') && ligneTitre(l.trimEnd().trimEnd(':'))))
                // A total belongs to the amounts above it.
                if (((!vide && !dansBloc) || ouvre) && !Totaux.estTotal(l)) bornes.add(i)
                dansBloc = !vide
            }
        }
        if (bornes.isEmpty()) return emptyList()
        if (parTitres && bornes[0] != 0 && ls.subList(0, bornes[0]).any { it.isNotBlank() }) bornes.add(0, 0)
        val brut = bornes.mapIndexed { k, s ->
            val e = bornes.getOrNull(k + 1) ?: ls.size
            val corps = ls.subList(s, e).joinToString("\n")
            Section(titreMd(ls[s]) ?: titreDeBloc(corps), s until e, hashtags(corps), mots(corps))
        }
        if (parTitres) return brut
        val fus = mutableListOf<Section>()
        var racinesSujet: Set<String> = emptySet()
        for (s in brut) {
            val r = racines(ls.subList(s.lignes.first, s.lignes.last + 1).joinToString("\n"))
            val cur = fus.lastOrNull()
            val nouveau = if (cur == null) true else {
                val partageTag = s.tags.any { it in cur.tags }
                val autresTags = s.tags.isNotEmpty() && cur.tags.isNotEmpty() && !partageTag
                val communs = r.count { it in racinesSujet }
                val titre = s.lignes.last > s.lignes.first && ligneTitre(ls[s.lignes.first]) && communs == 0 && !partageTag
                val sansLien = !partageTag && communs == 0 && r.size >= 6 && racinesSujet.size >= 6
                autresTags || titre || sansLien
            }
            if (nouveau) {
                racinesSujet = r
                fus.add(s)
            } else {
                racinesSujet = racinesSujet + r
                fus[fus.size - 1] = cur!!.copy(
                    lignes = cur.lignes.first..s.lignes.last,
                    mots = cur.mots + s.mots,
                    tags = cur.tags + s.tags.filter { it !in cur.tags },
                )
            }
        }
        return fus
    }

    // ------------------------------------------------------------ open loops (the desktop's open_loops)

    enum class Genre { PROMESSE, ATTENTE, QUESTION }

    /** Something promised, awaited or asked in free text, still open (no ✓ at the end of its line). */
    data class Boucle(val ligne: Int, val genre: Genre, val texte: String, val personne: String?)

    const val BOUCLE_FERMEE = " ✓"

    private val PROMESSES = listOf(
        "je dois ", "il faut que je ", "faut que je ", "j'ai promis", "je lui ai promis", "je vais lui ", "je vais leur ",
        "je vais te ", "je vais vous ", "je vais rappeler", "je vais appeler", "je vais envoyer", "je vais vérifier", "je vais demander",
        "je vais écrire", "je vais confirmer", "je vais répondre", "je lui reviens", "je te reviens", "je vous reviens",
        "à vérifier", "à confirmer", "à rappeler", "à suivre",
        "i need to ", "i have to ", "i must ", "i promised", "i'll get back", "i'll send", "i'll call", "i'll check", "i'll ask",
        "i'll email", "i'll write", "i'll confirm", "i owe ", "to follow up", "follow up with", "to confirm", "to double-check",
    )
    private val ATTENTES = listOf(
        "doit me revenir", "doit me rappeler", "doit me répondre", "doit m'envoyer", "doit me confirmer", "doit me dire", "doivent me ",
        "doit nous revenir", "doit nous répondre", "j'attends ", "attendre la réponse", "attendre le retour",
        "pas encore de réponse", "pas de nouvelles", "pas eu de nouvelles", "waiting for", "waiting on", "will get back to me",
        "should get back to me", "to get back to me", "to hear back", "haven't heard", "owes me",
    )
    private val PAS_DES_GENS = setOf(
        "Je", "J", "Il", "Elle", "On", "Nous", "Vous", "Ils", "Elles", "Le", "La", "Les", "Un", "Une", "Des", "Ce", "Ça", "Ca", "Cette",
        "Mon", "Ma", "Mes", "Ton", "Ta", "Son", "Sa", "Si", "Et", "Mais", "Pour", "Pas", "Est", "Faut", "Demain", "Aujourd", "Hier",
        "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche", "Janvier", "Février", "Mars", "Avril", "Mai", "Juin",
        "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre", "I", "The", "A", "An", "We", "You", "He", "She", "They", "It",
        "My", "Our", "To", "Need", "Waiting", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "Today",
        "Tomorrow", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
        "December", "OK", "TODO", "TBD", "Qui", "Quoi", "Quand", "Où", "Comment", "Pourquoi", "Tout", "Tous", "Plus", "Admin", "Create",
        "Est-ce", "Mettre", "Demandes", "Demander", "Au", "Aux", "Du", "De", "En", "Par", "Sur", "Avec", "Dans",
    )
    private val VERBES_SUJET = setOf("doit", "doivent", "va", "vont", "devait", "a", "should", "will", "owes", "has", "must")

    private fun personne(texte: String): String? {
        val mots = texte.split(Regex("[^\\p{L}\\p{N}'-]+")).filter { it.isNotEmpty() }
        return mots.withIndex().firstOrNull { (i, w) ->
            w.codePointCount(0, w.length) >= 2 &&
                (i > 0 || mots.getOrNull(1)?.lowercase() in VERBES_SUJET) &&
                w[0].isUpperCase() && w.drop(1).all { it.isLowerCase() || it == '-' } &&
                w !in PAS_DES_GENS
        }?.value
    }

    /** The open loops of a note, in order (the desktop's `open_loops`). */
    fun boucles(texte: String): List<Boucle> {
        val toutes = lignes(texte)
        val out = mutableListOf<Boucle>()
        for ((i, brut) in toutes.withIndex()) {
            val t = brut.trim()
            if (t.isEmpty() || caseACocher(t) != null || titreMd(t) != null || t.startsWith("![") || t.startsWith("#")) continue
            if (t.endsWith("✓") || t.endsWith("✔") || t.endsWith("✔\uFE0F")) continue
            val corps = (puceLibre(t) ?: t).trim()
            if (corps.startsWith("|") || corps.contains("<br") || corps.contains("](") || corps.codePointCount(0, corps.length) > 160) continue
            val haut = corps.uppercase()
            if (listOf("FAIT", "DONE", "OK ", "RÉGLÉ", "REGLE").any { haut.startsWith(it) } ||
                listOf("PASS", "MOT DE PASSE", "PWD").any { haut.contains(it) }) continue
            val bas = " " + corps.lowercase().replace('’', '\'')
            fun a(liste: List<String>) = liste.any { bas.contains(" $it") || bas.contains(",$it") }
            val genre = when {
                a(ATTENTES) -> Genre.ATTENTE
                a(PROMESSES) -> Genre.PROMESSE
                corps.endsWith("?") && corps.split(Regex("\\s+")).count { it.isNotEmpty() } in 3..16 && !corps.contains("://") &&
                    listOf(" vous ", " votre ", " vos ", "voulez", "avez-vous", "pouvez", "pouvons", " you ", " your ").none { bas.contains(it) } &&
                    toutes.getOrNull(i + 1).let { it == null || it.isBlank() || it.trimEnd().endsWith("?") } -> Genre.QUESTION
                else -> continue
            }
            out.add(Boucle(i, genre, corps, personne(corps)))
        }
        return out
    }

    /** Closes a loop: « ✓ » at the end of its line. */
    fun fermerBoucle(texte: String, ligne: Int): String {
        val ls = texte.split('\n').toMutableList()
        if (ligne in ls.indices) ls[ligne] = ls[ligne].trimEnd() + BOUCLE_FERMEE
        return ls.joinToString("\n")
    }

    /** Another note seems to answer a loop: same person (when there is one) and shared words. */
    fun repondABoucle(b: Boucle, autre: String): Boolean {
        val miennes = racines(b.texte)
        if (miennes.isEmpty()) return false
        val leurs = racines(autre)
        val dePersonne = b.personne?.let { racines(it) } ?: emptySet()
        val communes = miennes.count { it in leurs && it !in dePersonne }
        return if (b.personne != null) {
            autre.split(Regex("[^\\p{L}\\p{N}-]+")).any { it == b.personne } && communes >= 1
        } else communes >= 2
    }

    /** Several topics, each with a few words: suggest splitting (the desktop's `split_suggestion`). */
    fun suggestionSeparer(texte: String): List<Section>? {
        val s = sections(texte)
        return if (s.size >= 2 && s.all { it.mots >= 2 }) s else null
    }

    /**
     * The scissors on a selection (the desktop's `cut_out`): its lines
     * ([premiere]..[derniere], blank edges left out) as a topic to cut out of
     * the note. Null when nothing would be cut, or when the whole note would leave.
     */
    fun decouper(texte: String, premiere: Int, derniere: Int): Section? {
        val ls = lignes(texte)
        fun pleine(i: Int) = ls.getOrNull(i)?.isNotBlank() == true
        val debut = (premiere..derniere).firstOrNull(::pleine) ?: return null
        val fin = (premiere..derniere).reversed().first(::pleine)
        if (ls.indices.filter(::pleine).all { it in debut..fin }) return null
        val corps = ls.subList(debut, fin + 1).joinToString("\n")
        return Section(titreCourt(corps), debut..fin, hashtags(corps), mots(corps))
    }

    /** A topic's lines as a new note's text. */
    fun texteSection(texte: String, lignes: IntRange): String =
        lignes(texte).let { ls -> ls.subList(lignes.first, (lignes.last + 1).coerceAtMost(ls.size)).joinToString("\n").trim() }

    /** The note without one topic's lines. */
    fun sansSection(texte: String, lignes: IntRange): String =
        lignes(texte).filterIndexed { i, _ -> i !in lignes }.joinToString("\n").trimEnd()

    /** Where notes with these hashtags usually live (the desktop's `folder_for_tags`). */
    fun dossierPourTags(notes: List<Pair<String, List<String>>>, tags: List<String>): String? {
        val score = sortedMapOf<String, Int>()
        for ((dossier, nt) in notes) {
            if (dossier.isEmpty()) continue
            val n = tags.count { it in nt }
            if (n > 0) score[dossier] = (score[dossier] ?: 0) + n
        }
        return score.maxByOrNull { it.value }?.key
    }

    // ------------------------------------------------------------ titles

    private fun titreCourt(texte: String): String {
        val premiere = lignes(texte).map { it.trim() }.firstOrNull { it.isNotEmpty() } ?: ""
        // A task's box is not part of its title.
        val p = premiere.trimStart('#', '-', '*', ' ').let { s ->
            listOf("[ ]", "[x]", "[X]").firstOrNull { s.startsWith(it) }?.let { s.substring(it.length).trimStart() } ?: s
        }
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
