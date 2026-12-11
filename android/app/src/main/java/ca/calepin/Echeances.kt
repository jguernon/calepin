package ca.calepin

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime

/**
 * Due dates read locally from the text of tasks (port of the desktop's
 * `due_in_text` / `due_label` in src/remember.rs): « demain 17h »,
 * « vendredi », « 15 décembre », « 2026-12-15 », « 24/12 », « friday 3pm »…
 */
object Echeances {
    private val MOIS_FR = listOf("janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc")
    private val MOIS_EN = listOf("jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec")
    private val JOURS_FR = listOf("lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche")
    private val JOURS_EN = listOf("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")
    private val MOIS_LONGS = listOf("janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre")
    private val MONTHS = listOf("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")

    private fun octets(s: String) = s.toByteArray(Charsets.UTF_8).size

    /** Like Rust's `str::parse::<u32>()`: digits, an optional leading '+'. */
    private fun u32(s: String): Int? {
        val d = s.removePrefix("+")
        if (d.isEmpty() || d.length > 10 || !d.all { it in '0'..'9' }) return null
        return d.toLongOrNull()?.takeIf { it <= Int.MAX_VALUE }?.toInt()
    }

    private fun date(y: Int, m: Int, d: Int): LocalDate? = runCatching { LocalDate.of(y, m, d) }.getOrNull()

    private fun moisDe(mot: String): Int? {
        val w = mot.trimEnd('.')
        if (octets(w) < 3) return null
        val alt = w.replace("fev", "fév").replace("aou", "aoû").replace("dec", "déc")
        for (i in 0 until 12) {
            if (w.startsWith(MOIS_FR[i]) || alt.startsWith(MOIS_FR[i]) || w.startsWith(MOIS_EN[i])) return i + 1
        }
        return null
    }

    /** A date without a year: the next one (up to two months back counts as this year: overdue). */
    private fun deduireAnnee(auj: LocalDate, m: Int, d: Int): LocalDate? {
        val cette = date(auj.year, m, d) ?: return null
        return if (cette.isBefore(auj.minusDays(60))) date(auj.year + 1, m, d) else cette
    }

    private fun prochain(auj: LocalDate, jour: DayOfWeek): LocalDate {
        val avance = (jour.value - auj.dayOfWeek.value + 7) % 7
        return auj.plusDays(avance.toLong())
    }

    private fun rognerSauf(w: String, garder: (Char) -> Boolean): String = w.trim { !garder(it) }

    /** The time in the 4 words from [i]; null (for the whole search) on an unreadable one, as the desktop. */
    private fun heure(mots: List<String>, i: Int): LocalTime? {
        for (brut in mots.drop(i).take(4)) {
            val w = rognerSauf(brut) { it.isLetterOrDigit() || it == ':' }
            val k = w.indexOfFirst { it == 'h' || it == ':' }
            val (h, m) = when {
                k >= 0 -> {
                    val h = u32(w.substring(0, k)) ?: return null
                    val mm = w.substring(k + 1)
                    h to (if (mm.isEmpty()) 0 else u32(mm) ?: return null)
                }
                w.endsWith("pm") -> ((u32(w.dropLast(2)) ?: return null) % 12 + 12) to 0
                w.endsWith("am") -> ((u32(w.dropLast(2)) ?: return null) % 12) to 0
                else -> continue
            }
            return if (h in 0..23 && m in 0..59) LocalTime.of(h, m) else null
        }
        return null
    }

    private fun num(s: String): Int? {
        var t = s
        for (suf in listOf("er", "st", "nd", "th")) while (t.endsWith(suf)) t = t.dropLast(suf.length)
        return u32(t)
    }

    private fun dateDuMot(w: String, i: Int, mots: List<String>, auj: LocalDate): LocalDate? {
        when (w) {
            "aujourd'hui", "aujourd’hui", "today", "tonight" -> return auj
            "demain", "tomorrow" -> return auj.plusDays(1)
            "après-demain" -> return auj.plusDays(2)
        }
        val k = (JOURS_FR + JOURS_EN).indexOf(w)
        if (k >= 0) return prochain(auj, DayOfWeek.of(k % 7 + 1))
        // 2026-12-15
        val p = w.split('-')
        if (p.size == 3 && octets(p[0]) == 4) {
            return date(p[0].toIntOrNull() ?: return null, u32(p[1]) ?: return null, u32(p[2]) ?: return null)
        }
        // 15/12 or 15/12/2026 (day first, as in Québec)
        val q = w.split('/')
        if (q.size in 2..3 && q.all { x -> x.isNotEmpty() && x.all { it in '0'..'9' } }) {
            val d = u32(q[0]) ?: return null
            val m = u32(q[1]) ?: return null
            return if (q.size == 3) {
                val y = q[2].toIntOrNull() ?: return null
                date(if (y < 100) 2000 + y else y, m, d)
            } else deduireAnnee(auj, m, d)
        }
        // "15 décembre", "1er déc", "december 15"
        val d = num(w)
        val m = mots.getOrNull(i + 1)?.let { moisDe(it) }
        if (d != null && m != null) return deduireAnnee(auj, m, d)
        val m2 = moisDe(w)
        val d2 = mots.getOrNull(i + 1)?.let { num(rognerSauf(it) { c -> c.isLetterOrDigit() }) }
        if (m2 != null && d2 != null) return deduireAnnee(auj, m2, d2)
        return null
    }

    /** A due date in free text, as "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM". */
    fun dansTexte(texte: String, auj: LocalDate): String? {
        val bas = texte.lowercase()
        val mots = bas.split { it.isWhitespace() || it == ',' || it == '(' || it == ')' }.filter { it.isNotEmpty() }
        for ((i, brut) in mots.withIndex()) {
            val w = rognerSauf(brut) { it.isLetterOrDigit() || it == '-' || it == '/' || it == '\'' }
            val d = dateDuMot(w, i, mots, auj) ?: continue
            val h = heure(mots, i)
            return if (h != null) "${d}T%02d:%02d".format(h.hour, h.minute) else d.toString()
        }
        return null
    }

    private inline fun String.split(sep: (Char) -> Boolean): List<String> {
        val out = ArrayList<String>()
        val sb = StringBuilder()
        for (c in this) if (sep(c)) { out.add(sb.toString()); sb.setLength(0) } else sb.append(c)
        out.add(sb.toString())
        return out
    }

    /** Parses a due string back: the day, and the time if any. */
    fun lire(s: String): Pair<LocalDate, LocalTime?>? {
        if (s.length >= 16 && s[10] == 'T') {
            val d = runCatching { LocalDate.parse(s.substring(0, 10)) }.getOrNull()
            val t = runCatching { LocalTime.parse(s.substring(11, 16)) }.getOrNull()
            if (d != null && t != null && s.length == 16) return d to t
        }
        if (s.length < 10) return null
        return runCatching { LocalDate.parse(s.substring(0, 10)) }.getOrNull()?.let { it to null }
    }

    /** Past at [maintenant]? A day alone is due at its end. */
    fun enRetard(due: String, maintenant: LocalDateTime): Boolean {
        val (d, t) = lire(due) ?: return false
        return d.atTime(t ?: LocalTime.of(23, 59, 59)).isBefore(maintenant)
    }

    /** "📅 demain 17 h", "📅 15 décembre", "📅 Dec 15, 2027" (Jasette's deadline chips' wording). */
    fun libelle(due: String, auj: LocalDate, anglais: Boolean): String? {
        val (jour, t) = lire(due) ?: return null
        val ecart = java.time.temporal.ChronoUnit.DAYS.between(auj, jour)
        val autreAnnee = jour.year != auj.year
        val date = when {
            ecart == 0L -> if (anglais) "today" else "aujourd'hui"
            ecart == 1L -> if (anglais) "tomorrow" else "demain"
            ecart == -1L -> if (anglais) "yesterday" else "hier"
            !anglais -> {
                val n = if (jour.dayOfMonth == 1) "1er" else jour.dayOfMonth.toString()
                val d = "$n ${MOIS_LONGS[jour.monthValue - 1]}"
                if (autreAnnee) "$d ${jour.year}" else d
            }
            else -> {
                val d = "${MONTHS[jour.monthValue - 1]} ${jour.dayOfMonth}"
                if (autreAnnee) "$d, ${jour.year}" else d
            }
        }
        if (t == null) return "📅 $date"
        val (hh, mm) = t.hour to t.minute
        val h = if (anglais) {
            val h12 = if (hh % 12 == 0) 12 else hh % 12
            val ap = if (hh < 12) "AM" else "PM"
            if (mm == 0) "$h12 $ap" else "$h12:%02d $ap".format(mm)
        } else if (mm == 0) "$hh h" else "$hh h %02d".format(mm)
        return "📅 $date $h"
    }
}
