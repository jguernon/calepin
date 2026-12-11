import Foundation

/// A calendar day (Java's `LocalDate`, proleptic Gregorian), without time zones.
struct Jour: Comparable, Hashable, CustomStringConvertible {
    let annee: Int
    let mois: Int
    let jour: Int

    /// nil for an impossible date (« 31 février »), like `LocalDate.of` throwing.
    static func de(_ a: Int, _ m: Int, _ j: Int) -> Jour? {
        guard m >= 1 && m <= 12 && j >= 1 && a >= -999_999 && a <= 999_999 else { return nil }
        guard j <= Jour.joursDansMois(a, m) else { return nil }
        return Jour(annee: a, mois: m, jour: j)
    }

    static func bissextile(_ a: Int) -> Bool { (a % 4 == 0 && a % 100 != 0) || a % 400 == 0 }

    static func joursDansMois(_ a: Int, _ m: Int) -> Int {
        switch m {
        case 2: return bissextile(a) ? 29 : 28
        case 4, 6, 9, 11: return 30
        default: return 31
        }
    }

    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    var numero: Int {
        let y = mois <= 2 ? annee - 1 : annee
        let era = (y >= 0 ? y : y - 399) / 400
        let yoe = y - era * 400
        let mp = (mois + 9) % 12
        let doy = (153 * mp + 2) / 5 + jour - 1
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
        return era * 146097 + doe - 719468
    }

    static func depuisNumero(_ z0: Int) -> Jour {
        let z = z0 + 719468
        let era = (z >= 0 ? z : z - 146096) / 146097
        let doe = z - era * 146097
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
        let mp = (5 * doy + 2) / 153
        let d = doy - (153 * mp + 2) / 5 + 1
        let m = mp < 10 ? mp + 3 : mp - 9
        return Jour(annee: yoe + era * 400 + (m <= 2 ? 1 : 0), mois: m, jour: d)
    }

    func plus(_ jours: Int) -> Jour { Jour.depuisNumero(numero + jours) }

    /// 1 = Monday … 7 = Sunday (Java's `DayOfWeek.value`).
    var jourSemaine: Int {
        let n = numero // 1970-01-01 was a Thursday (4)
        return ((n % 7 + 7) % 7 + 3) % 7 + 1
    }

    static func < (a: Jour, b: Jour) -> Bool { a.numero < b.numero }

    var description: String {
        let a = annee >= 0 && annee < 10000 ? String(format: "%04d", annee) : "\(annee)"
        return "\(a)-\(deuxChiffres(mois))-\(deuxChiffres(jour))"
    }

    /// The local day of a moment.
    static func de(_ date: Date, _ cal: Calendar = .current) -> Jour {
        let c = cal.dateComponents([.year, .month, .day], from: date)
        return Jour(annee: c.year!, mois: c.month!, jour: c.day!)
    }

    static var aujourdhui: Jour { de(Date()) }
}

/// Due dates read locally from the text of tasks (port of Android's
/// Echeances.kt, the desktop's `due_in_text` / `due_label`).
enum Echeances {
    private static let moisFr = ["janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc"]
    private static let moisEn = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
    private static let joursFr = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"]
    private static let joursEn = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
    static let moisLongs = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"]
    static let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

    private static func octets(_ s: String) -> Int { s.utf8.count }

    /// Like Rust's `str::parse::<u32>()`: digits, an optional leading '+'.
    private static func u32(_ s: String) -> Int? {
        let d = s.hasPrefix("+") ? String(s.dropFirst()) : s
        guard !d.isEmpty, d.utf16.count <= 10, d.utf16.allSatisfy(Car.estAsciiChiffre), let v = Int(d), v <= Int(Int32.max) else { return nil }
        return v
    }

    private static func moisDe(_ mot: String) -> Int? {
        let w = mot.rognerFin(".")
        if octets(w) < 3 { return nil }
        let alt = w.replacingOccurrences(of: "fev", with: "fév").replacingOccurrences(of: "aou", with: "aoû").replacingOccurrences(of: "dec", with: "déc")
        for i in 0..<12 where w.hasPrefix(moisFr[i]) || alt.hasPrefix(moisFr[i]) || w.hasPrefix(moisEn[i]) {
            return i + 1
        }
        return nil
    }

    /// A date without a year: the next one (up to two months back counts as this year: overdue).
    private static func deduireAnnee(_ auj: Jour, _ m: Int, _ d: Int) -> Jour? {
        guard let cette = Jour.de(auj.annee, m, d) else { return nil }
        return cette < auj.plus(-60) ? Jour.de(auj.annee + 1, m, d) : cette
    }

    private static func prochain(_ auj: Jour, _ jour: Int) -> Jour {
        auj.plus((jour - auj.jourSemaine + 7) % 7)
    }

    /// Trims, at both ends, the characters that don't pass `garder`.
    private static func rognerSauf(_ w: String, _ garder: (UInt16) -> Bool) -> String {
        let u = U16(w)
        var i = 0, j = u.count
        while i < j && !garder(u[i]) { i += 1 }
        while j > i && !garder(u[j - 1]) { j -= 1 }
        return u.sub(i, j)
    }

    /// The time in the 4 words from `i`; nil (for the whole search) on an unreadable one, as the desktop.
    private static func heure(_ mots: [String], _ i: Int) -> (Int, Int)? {
        let deux = Car.de(":"), h = Car.de("h")
        for brut in mots.dropFirst(i).prefix(4) {
            let w = rognerSauf(brut) { Car.estLettreOuChiffre($0) || $0 == deux }
            let u = U16(w)
            var hh = 0, mm = 0
            if let k = u.u.firstIndex(where: { $0 == h || $0 == deux }) {
                guard let x = u32(u.sub(0, k)) else { return nil }
                let reste = u.sub(k + 1)
                if reste.isEmpty { mm = 0 } else { guard let y = u32(reste) else { return nil }; mm = y }
                hh = x
            } else if w.hasSuffix("pm") {
                guard let x = u32(String(w.dropLast(2))) else { return nil }
                hh = x % 12 + 12
            } else if w.hasSuffix("am") {
                guard let x = u32(String(w.dropLast(2))) else { return nil }
                hh = x % 12
            } else {
                continue
            }
            return (0...23).contains(hh) && (0...59).contains(mm) ? (hh, mm) : nil
        }
        return nil
    }

    private static func num(_ s: String) -> Int? {
        var t = s
        for suf in ["er", "st", "nd", "th"] {
            while t.hasSuffix(suf) { t = String(t.dropLast(suf.count)) }
        }
        return u32(t)
    }

    private static func dateDuMot(_ w: String, _ i: Int, _ mots: [String], _ auj: Jour) -> Jour? {
        switch w {
        case "aujourd'hui", "aujourd’hui", "today", "tonight": return auj
        case "demain", "tomorrow": return auj.plus(1)
        case "après-demain": return auj.plus(2)
        default: break
        }
        if let k = (joursFr + joursEn).firstIndex(of: w) { return prochain(auj, k % 7 + 1) }
        // 2026-12-15
        let p = w.components(separatedBy: "-")
        if p.count == 3 && octets(p[0]) == 4 {
            guard let a = Int(p[0]), let m = u32(p[1]), let d = u32(p[2]) else { return nil }
            return Jour.de(a, m, d)
        }
        // 15/12 or 15/12/2026 (day first, as in Québec)
        let q = w.components(separatedBy: "/")
        if (2...3).contains(q.count) && q.allSatisfy({ !$0.isEmpty && $0.utf16.allSatisfy(Car.estAsciiChiffre) }) {
            guard let d = u32(q[0]), let m = u32(q[1]) else { return nil }
            if q.count == 3 {
                guard let y = Int(q[2]) else { return nil }
                return Jour.de(y < 100 ? 2000 + y : y, m, d)
            }
            return deduireAnnee(auj, m, d)
        }
        // "15 décembre", "1er déc", "december 15"
        let suivant = i + 1 < mots.count ? mots[i + 1] : nil
        if let d = num(w), let s = suivant, let m = moisDe(s) { return deduireAnnee(auj, m, d) }
        if let m2 = moisDe(w), let s = suivant, let d2 = num(rognerSauf(s, Car.estLettreOuChiffre)) { return deduireAnnee(auj, m2, d2) }
        return nil
    }

    /// A due date in free text, as "YYYY-MM-DD" or "YYYY-MM-DDTHH:MM".
    static func dansTexte(_ texte: String, _ auj: Jour) -> String? {
        let bas = texte.lowercased()
        let sep: Set<UInt16> = [Car.de(","), Car.de("("), Car.de(")")]
        var mots: [String] = []
        let u = U16(bas)
        var debut = 0
        for (k, c) in u.u.enumerated() where Car.estBlanc(c) || sep.contains(c) {
            mots.append(u.sub(debut, k))
            debut = k + 1
        }
        mots.append(u.sub(debut))
        mots = mots.filter { !$0.isEmpty }
        let garder: Set<UInt16> = [Car.de("-"), Car.de("/"), Car.de("'")]
        for (i, brut) in mots.enumerated() {
            let w = rognerSauf(brut) { Car.estLettreOuChiffre($0) || garder.contains($0) }
            guard let d = dateDuMot(w, i, mots, auj) else { continue }
            if let (h, m) = heure(mots, i) { return "\(d)T\(deuxChiffres(h)):\(deuxChiffres(m))" }
            return d.description
        }
        return nil
    }

    private static func lireJour(_ s: String) -> Jour? {
        let u = Array(s.utf8)
        guard u.count == 10, u[4] == UInt8(ascii: "-"), u[7] == UInt8(ascii: "-") else { return nil }
        let p = s.split(separator: "-").map(String.init)
        guard p.count == 3, p.allSatisfy({ $0.utf8.allSatisfy { $0 >= 48 && $0 <= 57 } }),
              let a = Int(p[0]), let m = Int(p[1]), let j = Int(p[2]) else { return nil }
        return Jour.de(a, m, j)
    }

    private static func lireHeure(_ s: String) -> (Int, Int)? {
        let u = Array(s.utf8)
        guard u.count == 5, u[2] == UInt8(ascii: ":"), let h = Int(s.prefix(2)), let m = Int(s.suffix(2)),
              s.prefix(2).utf8.allSatisfy({ $0 >= 48 && $0 <= 57 }), s.suffix(2).utf8.allSatisfy({ $0 >= 48 && $0 <= 57 }),
              (0...23).contains(h), (0...59).contains(m) else { return nil }
        return (h, m)
    }

    /// Parses a due string back: the day, and the time if any.
    static func lire(_ s: String) -> (Jour, (Int, Int)?)? {
        let u = U16(s)
        if u.count >= 16 && u[10] == Car.de("T") {
            if let d = lireJour(u.sub(0, 10)), let t = lireHeure(u.sub(11, 16)), u.count == 16 { return (d, t) }
        }
        if u.count < 10 { return nil }
        guard let d = lireJour(u.sub(0, 10)) else { return nil }
        return (d, nil)
    }

    /// Past at the given moment? A day alone is due at its end.
    static func enRetard(_ due: String, _ jour: Jour, _ secondes: Int) -> Bool {
        guard let (d, t) = lire(due) else { return false }
        let s = t.map { $0.0 * 3600 + $0.1 * 60 } ?? (23 * 3600 + 59 * 60 + 59)
        return d < jour || (d == jour && s < secondes)
    }

    static func enRetard(_ due: String, maintenant: Date = Date()) -> Bool {
        let c = Calendar.current.dateComponents([.hour, .minute, .second], from: maintenant)
        return enRetard(due, Jour.de(maintenant), c.hour! * 3600 + c.minute! * 60 + c.second!)
    }

    /// "📅 demain 17 h", "📅 15 décembre", "📅 Dec 15, 2027" (Jasette's deadline chips' wording).
    static func libelle(_ due: String, _ auj: Jour, _ anglais: Bool) -> String? {
        guard let (jour, t) = lire(due) else { return nil }
        let ecart = jour.numero - auj.numero
        let autreAnnee = jour.annee != auj.annee
        let date: String
        if ecart == 0 {
            date = anglais ? "today" : "aujourd'hui"
        } else if ecart == 1 {
            date = anglais ? "tomorrow" : "demain"
        } else if ecart == -1 {
            date = anglais ? "yesterday" : "hier"
        } else if !anglais {
            let n = jour.jour == 1 ? "1er" : "\(jour.jour)"
            let d = "\(n) \(moisLongs[jour.mois - 1])"
            date = autreAnnee ? "\(d) \(jour.annee)" : d
        } else {
            let d = "\(months[jour.mois - 1]) \(jour.jour)"
            date = autreAnnee ? "\(d), \(jour.annee)" : d
        }
        guard let (hh, mm) = t else { return "📅 \(date)" }
        let h: String
        if anglais {
            let h12 = hh % 12 == 0 ? 12 : hh % 12
            let ap = hh < 12 ? "AM" : "PM"
            h = mm == 0 ? "\(h12) \(ap)" : "\(h12):\(deuxChiffres(mm)) \(ap)"
        } else {
            h = mm == 0 ? "\(hh) h" : "\(hh) h \(deuxChiffres(mm))"
        }
        return "📅 \(date) \(h)"
    }
}
