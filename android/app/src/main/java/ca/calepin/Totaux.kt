package ca.calepin

/**
 * Amounts in a note's lines (« Loyer 900 $ », « +50 », « 12,50 CAD »…) and the
 * line that adds them up: `Total = 1 020,50 $` (port of the desktop's
 * src/totals.rs: same rules, same tests). That line is plain text, so it syncs
 * and shows everywhere; it is kept up to date while the note is edited, with an
 * empty line above it to add more amounts.
 *
 * A list goes from a heading, a `---` or the previous total to the next one.
 */
object Totaux {
    /** Amounts count in ten-thousandths: sums stay exact. */
    private const val UNITE = 10_000L

    private enum class Devise { CAD, DOLLAR, USD, EUR, GBP, CHF, AUD, JPY, MXN }

    /** The words that name a currency, after (or before) a number. */
    private val CODES = mapOf(
        "cad" to Devise.CAD, "usd" to Devise.USD, "eur" to Devise.EUR, "gbp" to Devise.GBP, "chf" to Devise.CHF, "aud" to Devise.AUD,
        "jpy" to Devise.JPY, "mxn" to Devise.MXN, "dollar" to Devise.DOLLAR, "dollars" to Devise.DOLLAR, "piastre" to Devise.DOLLAR,
        "piastres" to Devise.DOLLAR, "euro" to Devise.EUR, "euros" to Devise.EUR,
    )

    /** Right before a number without a currency, these say it is not an amount. */
    private val PAS_DE_L_ARGENT = setOf(
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january",
        "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "janv", "févr", "avr",
        "juil", "sept", "oct", "nov", "déc", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "dec", "version", "page", "chapitre", "chapter",
        "saison", "season", "épisode", "episode", "code", "nip", "pin", "passe", "password", "mdp", "tél", "tel", "téléphone", "phone", "cell",
        "poste", "compte", "account", "numéro", "number", "no", "app", "apt", "bus", "route", "salle", "room", "vers", "à", "at",
    )

    /** [sur]: surely a sum of money: a currency, a sign, or cents. */
    private class Montant(val valeur: Long, val devise: Devise?, val sur: Boolean)

    /** [puceMoins]: a bullet that may be a minus (« - 20 »). */
    private class Ligne(val no: Int, val montant: Montant, val puceMoins: Boolean)

    private class Liste(val debut: Int) {
        val lignes = mutableListOf<Ligne>()
        /** Some line starts with a +: then a leading - is a minus, not a bullet. */
        var signee = false
        /** Lines with something written on them. */
        var ecrites = 0
        var total: Int? = null
    }

    private fun espace(c: Char) = c == ' ' || c == '\t' || c == '\u00a0' || c == '\u202f' || c == '\u2009'
    private fun moins(c: Char) = c == '-' || c == '−' || c == '–'
    private fun chiffre(c: Char) = c in '0'..'9'

    private fun symbole(c: Char) = when (c) {
        '$' -> Devise.DOLLAR
        '€' -> Devise.EUR
        '£' -> Devise.GBP
        else -> null
    }

    /** Whose dollars: « CA$ », « $ US ». */
    private fun dollarsDe(mot: String) = when (mot) {
        "CA", "C", "CAD" -> Devise.CAD
        "US", "USD" -> Devise.USD
        else -> null
    }

    private fun motAvant(s: String, i: Int) = s.substring(0, i).takeLastWhile { it.isLetter() }
    private fun motA(s: String, i: Int) = s.drop(i).takeWhile { it.isLetter() }
    private fun chiffres(s: String, i: Int): Int {
        var n = 0
        while (i + n < s.length && chiffre(s[i + n])) n++
        return n
    }

    private class Nombre(val valeur: Long, val fin: Int, val decimales: Int)

    /** The number starting at [i]. */
    private fun nombre(s: String, i: Int): Nombre? {
        val premiers = chiffres(s, i)
        if (premiers == 0 || premiers > 9) return null
        var entier = s.substring(i, i + premiers).toLong()
        var fin = i + premiers
        // Thousands: « 14 200 », « 14,200 », « 14.200 ».
        var sep: Char? = null
        if (premiers <= 3 && s[i] != '0') {
            while (fin < s.length) {
                val c = s[fin]
                val groupe = (espace(c) && c != '\t') || c == ',' || c == '.' || c == '\''
                if (!groupe || (sep != null && sep != c) || chiffres(s, fin + 1) != 3 || entier >= 1_000_000_000) break
                entier = entier * 1000 + s.substring(fin + 1, fin + 4).toLong()
                fin += 4
                sep = c
            }
        }
        var valeur = entier * UNITE
        var decimales = 0
        if (fin < s.length && (s[fin] == ',' || s[fin] == '.') && sep != s[fin]) {
            decimales = chiffres(s, fin + 1)
            if (decimales > 0) {
                valeur += s.substring(fin + 1, fin + 1 + minOf(decimales, 4)).padEnd(4, '0').toLong()
                fin += 1 + decimales
            }
        }
        return Nombre(valeur, fin, decimales)
    }

    /** « 3 x » right before [i]: how many. */
    private fun quantite(s: String, i: Int): Long {
        val a = s.substring(0, i).trimEnd(::espace)
        if (a.isEmpty() || a.last() !in "xX×*@") return 1
        val b = a.dropLast(1).trimEnd(::espace)
        val n = b.takeLastWhile(::chiffre)
        if (n.isEmpty() || n.length > 4 || (b.length > n.length && !espace(b[b.length - n.length - 1]))) return 1
        return n.toLong()
    }

    /**
     * The amount written on a line (its markers already off): the last one with
     * a currency, else a number that ends the line or a signed one that starts it.
     */
    private fun montant(s: String): Montant? {
        var mieux: Montant? = null
        var i = 0
        while (i < s.length) {
            if (!chiffre(s[i])) {
                i++
                continue
            }
            val n = nombre(s, i)
            if (n == null) {
                i += chiffres(s, i)
                continue
            }
            val debut = i
            var fin = n.fin
            i = n.fin

            // The currency, before…
            var devise: Devise? = null
            var gauche = debut
            val pres = if (gauche > 0 && espace(s[gauche - 1])) gauche - 1 else gauche
            fun apresChiffre(k: Int) = s.substring(0, k).lastOrNull { !espace(it) }?.let(::chiffre) == true
            if (pres > 0) {
                val sym = symbole(s[pres - 1])
                if (sym != null) {
                    val mot = motAvant(s, pres - 1)
                    if (!apresChiffre(pres - 1)) {
                        val de = if (sym == Devise.DOLLAR) dollarsDe(mot) else null
                        devise = de ?: sym
                        gauche = pres - 1 - if (de != null) mot.length else 0
                    }
                } else {
                    val mot = motAvant(s, pres)
                    val code = if (mot.length == 3) CODES[mot.lowercase()] else null
                    if (code != null && !apresChiffre(pres - mot.length)) {
                        devise = code
                        gauche = pres - mot.length
                    }
                }
            }
            // … or after.
            if (devise == null) {
                val j = if (fin < s.length && espace(s[fin])) fin + 1 else fin
                val sym = s.getOrNull(j)?.let(::symbole)
                if (sym != null) {
                    devise = sym
                    fin = j + 1
                    if (sym == Devise.DOLLAR) {
                        val k = if (fin < s.length && espace(s[fin])) fin + 1 else fin
                        val mot = motA(s, k)
                        dollarsDe(mot)?.let {
                            devise = it
                            fin = k + mot.length
                        }
                    }
                } else {
                    val mot = motA(s, j)
                    CODES[mot.lowercase()]?.let {
                        devise = it
                        fin = j + mot.length
                    }
                }
            }

            // A sign stuck to it, with nothing stuck before the sign.
            var signe: Int? = null
            if (gauche > 0 && (moins(s[gauche - 1]) || s[gauche - 1] == '+')) {
                if (gauche > 1 && !espace(s[gauche - 2]) && s[gauche - 2] !in "(:=") continue
                signe = if (s[gauche - 1] == '+') 1 else -1
                gauche--
            } else if (gauche > 0) {
                val p = s[gauche - 1]
                val heure = p == ':' && gauche > 1 && chiffre(s[gauche - 2])
                val fois = p in "xX×@" && quantite(s, gauche) > 1
                if (heure || !(espace(p) || fois || p in ":(=*~\"«")) continue
            }
            // « 20h », « 2 % », « 1/2 », « 514-555 » are not amounts.
            val suivant = s.getOrNull(fin)
            if (suivant != null && (suivant.isLetterOrDigit() || suivant in "%°:")) continue
            if (devise == null && suivant != null && (suivant == '/' || moins(suivant))) continue
            val reste = s.substring(fin).firstOrNull { !espace(it) }
            if (reste == '%' || reste == '°') continue
            if (devise == null) {
                val finit = s.substring(fin).all { espace(it) || it in ".,;!)*" }
                val avant = s.substring(0, gauche).trimEnd { espace(it) || it in ":.=" }
                val commence = gauche == 0 && signe != null
                if (!(finit || commence) || avant.takeLastWhile { it.isLetter() }.lowercase() in PAS_DE_L_ARGENT || apresChiffre(gauche)) continue
                if (mieux?.devise != null) continue
            }
            mieux = Montant(n.valeur * (signe ?: 1) * quantite(s, gauche), devise, devise != null || signe != null || n.decimales == 2)
        }
        return mieux
    }

    private fun titre(l: String): Boolean {
        val n = l.takeWhile { it == '#' }.length
        return n in 1..6 && l.startsWith(" ", n)
    }

    /** The text after « Total = », if this is a total line. */
    private fun valeurTotal(l: String): String? {
        val x = l.trim()
        if (!x.startsWith("total", ignoreCase = true)) return null
        val r = x.drop(5).trimStart()
        return if (r.startsWith("=")) r.drop(1).trim() else null
    }

    /** Whether a line is a total kept up to date (shown in the accent color). */
    fun estTotal(l: String) = valeurTotal(l) != null

    private fun listes(texte: String): List<Liste> {
        val out = mutableListOf<Liste>()
        var l = Liste(0)
        fun fermer(i: Int) {
            out.add(l)
            l = Liste(i + 1)
        }
        for ((i, brut) in texte.split('\n').withIndex()) {
            val propre = brut.trim()
            if (estTotal(propre)) {
                l.total = i
                fermer(i)
                continue
            }
            if (titre(propre) || (propre.length >= 3 && propre.all { it == '-' })) {
                fermer(i)
                continue
            }
            // Hashtags at the end don't count.
            var s = propre.split(' ').dropLastWhile { it.isEmpty() || (it.startsWith("#") && it.length > 1) }.joinToString(" ")
            if (s.isEmpty()) continue
            l.ecrites++
            if ("](" in s || "://" in s) continue
            // The line's marker: a checkbox, a number, a bullet (or a sign).
            var marque: Char? = null
            if (s.length > 1 && espace(s[1]) && (moins(s[0]) || s[0] in "+*•")) {
                marque = s[0]
                s = s.drop(2)
                if (s.length >= 3 && s[0] == '[' && s[2] == ']') {
                    marque = null
                    s = s.drop(3)
                }
            } else {
                val n = chiffres(s, 0)
                if (n in 1..2 && s.getOrNull(n)?.let { it == '.' || it == ')' } == true && s.getOrNull(n + 1)?.let(::espace) == true) s = s.drop(n + 2)
            }
            s = s.trimStart(::espace)
            val m = montant(s) ?: continue
            val plus = marque == '+' || s[0] == '+'
            l.signee = l.signee || plus
            // « - Rabais -20 »: its own sign wins over the bullet.
            l.lignes.add(Ligne(i, Montant(m.valeur, m.devise, m.sur || plus), marque != null && moins(marque) && m.valeur > 0))
        }
        out.add(l)
        return out
    }

    /**
     * « Total = 1 020,50 $ »: one sum per currency. Bare numbers follow the list's
     * main one, a bare $ is Canadian when the list also says CAD.
     */
    private fun ligne(l: Liste, anglais: Boolean): String {
        val cad = l.lignes.any { it.montant.devise == Devise.CAD }
        fun propre(m: Montant) = if (m.devise == Devise.DOLLAR && cad) Devise.CAD else m.devise
        val compte = l.lignes.mapNotNull { propre(it.montant) }.groupingBy { it }.eachCount()
        val principale = compte.entries.sortedWith(compareByDescending<Map.Entry<Devise, Int>> { it.value }.thenBy { it.key }).firstOrNull()?.key
        val sommes = sortedMapOf<Int, Long>()
        for (x in l.lignes) {
            val v = if (x.puceMoins && l.signee) -x.montant.valeur else x.montant.valeur
            val d = (propre(x.montant) ?: principale)?.ordinal ?: -1
            sommes[d] = (sommes[d] ?: 0L) + v
        }
        return "Total = " + sommes.entries.joinToString(" + ") { (d, v) -> argent(v, Devise.entries.getOrNull(d), anglais) }
    }

    /** « 1 020,50 $ » or « $1,020.50 ». */
    private fun argent(valeur: Long, devise: Devise?, anglais: Boolean): String {
        val cents = (Math.abs(valeur) + 50) / 100
        var n = (cents / 100).toString().reversed().chunked(3).joinToString(if (anglais) "," else "\u00a0").reversed()
        if (cents % 100 != 0L) n += (if (anglais) "." else ",") + (cents % 100).toString().padStart(2, '0')
        val signe = if (valeur < 0 && cents > 0) "-" else ""
        val sym = when (devise) {
            null -> return signe + n
            Devise.DOLLAR -> "$"
            Devise.EUR -> "€"
            Devise.GBP -> "£"
            else -> return "$signe$n\u00a0${devise.name}"
        }
        return if (anglais) signe + sym + n else "$signe$n\u00a0$sym"
    }

    /** How an existing total is written (so two devices in two languages agree); null when it could be either. */
    private fun ecritEnAnglais(valeur: String): Boolean? {
        val v = valeur.trimStart('-')
        if (v.firstOrNull()?.let(::symbole) != null || '.' in v) return true
        if (Regex("\u00a0[0-9]").containsMatchIn(v) || v.any { symbole(it) != null }) return false
        if (',' !in v) return null
        return chiffres(v.substringAfter(','), 0) == 3
    }

    /** The list worth a total: several amounts, none added up yet. Returns its first line, for [ajouter]. */
    fun proposer(texte: String): Int? = listes(texte).firstOrNull { l ->
        l.total == null && l.lignes.size >= 2 && (l.lignes.count { it.montant.sur } >= 2 || l.lignes.size * 3 >= l.ecrites * 2)
    }?.debut

    /**
     * The list the Σ button adds up, for [ajouter]: the cursor's, else the one [proposer] would pick,
     * else any list with an amount. Asked for by hand, so a « Non merci » doesn't count. Null: no amount
     * left without a total (the desktop's `to_add`).
     */
    fun aAdditionner(texte: String, ligne: Int): Int? {
        val toutes = listes(texte)
        fun ouverte(l: Liste) = l.total == null && l.lignes.isNotEmpty()
        val ici = toutes.lastOrNull { it.debut <= ligne }?.takeIf(::ouverte)
        return ici?.takeIf { it.lignes.size >= 2 }?.debut ?: proposer(texte) ?: (ici ?: toutes.firstOrNull(::ouverte))?.debut
    }

    /** Whether a line is already counted in a total: a bullet there is part of the sum (« - 20 »), not a task to be. */
    fun compte(texte: String, ligne: Int) = listes(texte).any { l -> l.total != null && l.lignes.any { it.no == ligne } }

    /** What [proposer]'s list adds up to (for the question). */
    fun apercu(texte: String, debut: Int, anglais: Boolean): String =
        listes(texte).firstOrNull { it.debut == debut }?.let { ligne(it, anglais).removePrefix("Total = ") }.orEmpty()

    /**
     * Puts a total under the list that starts at line [debut], after an empty line
     * to go on. Returns the text and that empty line's number.
     */
    fun ajouter(texte: String, debut: Int, anglais: Boolean): Pair<String, Int>? {
        val l = listes(texte).firstOrNull { it.debut == debut && it.total == null } ?: return null
        val derniere = l.lignes.lastOrNull()?.no ?: return null
        val lignes = texte.split('\n').toMutableList()
        if (lignes.getOrNull(derniere + 1)?.isBlank() != true) lignes.add(derniere + 1, "")
        lignes.add(derniere + 2, ligne(l, anglais))
        if (lignes.getOrNull(derniere + 3)?.isNotBlank() == true) lignes.add(derniere + 3, "")
        return lignes.joinToString("\n") to derniere + 1
    }

    /** Brings every total up to date, each with an empty line above it. Null when nothing changes. */
    fun rafraichir(texte: String, anglais: Boolean): String? {
        val lignes = texte.split('\n').toMutableList()
        for (l in listes(texte).asReversed()) {
            val la = l.total ?: continue
            if (l.lignes.isEmpty()) continue
            lignes[la] = ligne(l, valeurTotal(lignes[la])?.let(::ecritEnAnglais) ?: anglais)
            if (la > 0 && lignes[la - 1].isNotBlank()) lignes.add(la, "")
        }
        return lignes.joinToString("\n").takeIf { it != texte }
    }
}
