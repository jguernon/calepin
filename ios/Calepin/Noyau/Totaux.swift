import Foundation

/// Amounts in a note's lines (« Loyer 900 $ », « +50 », « 12,50 CAD »…) and the
/// line that adds them up: `Total = 1 020,50 $` (port of the desktop's
/// src/totals.rs: same rules, same tests). That line is plain text, so it syncs
/// and shows everywhere; it is kept up to date while the note is edited, with an
/// empty line above it to add more amounts.
///
/// A list goes from a heading, a `---` or the previous total to the next one.
enum Totaux {
    /// Amounts count in ten-thousandths: sums stay exact.
    private static let unite: Int64 = 10_000

    private enum Devise: Int { case cad, dollar, usd, eur, gbp, chf, aud, jpy, mxn }

    /// The words that name a currency, after (or before) a number.
    private static let codes: [String: Devise] = [
        "cad": .cad, "usd": .usd, "eur": .eur, "gbp": .gbp, "chf": .chf, "aud": .aud, "jpy": .jpy, "mxn": .mxn,
        "dollar": .dollar, "dollars": .dollar, "piastre": .dollar, "piastres": .dollar, "euro": .eur, "euros": .eur,
    ]

    /// Right before a number without a currency, these say it is not an amount.
    private static let pasDeLArgent: Set<String> = [
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "january",
        "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "janv", "févr", "avr",
        "juil", "sept", "oct", "nov", "déc", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "dec", "version", "page", "chapitre", "chapter",
        "saison", "season", "épisode", "episode", "code", "nip", "pin", "passe", "password", "mdp", "tél", "tel", "téléphone", "phone", "cell",
        "poste", "compte", "account", "numéro", "number", "no", "app", "apt", "bus", "route", "salle", "room", "vers", "à", "at",
    ]

    /// `sur`: surely a sum of money: a currency, a sign, or cents.
    private struct Montant {
        let valeur: Int64
        let devise: Devise?
        var sur: Bool
    }

    /// `puceMoins`: a bullet that may be a minus (« - 20 »).
    private struct Ligne {
        let no: Int
        let montant: Montant
        let puceMoins: Bool
    }

    private struct Liste {
        let debut: Int
        var lignes: [Ligne] = []
        /// Some line starts with a +: then a leading - is a minus, not a bullet.
        var signee = false
        /// Lines with something written on them.
        var ecrites = 0
        var total: Int?
    }

    private typealias Texte = [Character]

    private static func espace(_ c: Character) -> Bool { " \t\u{a0}\u{202f}\u{2009}".contains(c) }
    private static func moins(_ c: Character) -> Bool { "-−–".contains(c) }
    private static func chiffre(_ c: Character) -> Bool { c >= "0" && c <= "9" && c.isASCII }

    private static func symbole(_ c: Character) -> Devise? {
        switch c {
        case "$": return .dollar
        case "€": return .eur
        case "£": return .gbp
        default: return nil
        }
    }

    /// Whose dollars: « CA$ », « $ US ».
    private static func dollarsDe(_ mot: String) -> Devise? {
        switch mot {
        case "CA", "C", "CAD": return .cad
        case "US", "USD": return .usd
        default: return nil
        }
    }

    private static func motAvant(_ s: Texte, _ i: Int) -> String {
        var d = i
        while d > 0 && s[d - 1].isLetter { d -= 1 }
        return String(s[d..<i])
    }

    private static func motA(_ s: Texte, _ i: Int) -> String {
        i < s.count ? String(s[i...].prefix { $0.isLetter }) : ""
    }

    private static func chiffres(_ s: Texte, _ i: Int) -> Int {
        i < s.count ? s[i...].prefix(while: chiffre).count : 0
    }

    private static func lire(_ s: Texte, _ a: Int, _ n: Int) -> Int64 { Int64(String(s[a..<a + n])) ?? 0 }

    /// The number starting at `i`.
    private static func nombre(_ s: Texte, _ i: Int) -> (valeur: Int64, fin: Int, decimales: Int)? {
        let premiers = chiffres(s, i)
        if premiers == 0 || premiers > 9 { return nil }
        var entier = lire(s, i, premiers)
        var fin = i + premiers
        // Thousands: « 14 200 », « 14,200 », « 14.200 ».
        var sep: Character?
        if premiers <= 3 && s[i] != "0" {
            while fin < s.count {
                let c = s[fin]
                let groupe = (espace(c) && c != "\t") || ",.'".contains(c)
                if !groupe || (sep != nil && sep != c) || chiffres(s, fin + 1) != 3 || entier >= 1_000_000_000 { break }
                entier = entier * 1000 + lire(s, fin + 1, 3)
                fin += 4
                sep = c
            }
        }
        var valeur = entier * unite
        var decimales = 0
        if fin < s.count, s[fin] == "," || s[fin] == ".", sep != s[fin] {
            decimales = chiffres(s, fin + 1)
            if decimales > 0 {
                let gardees = min(decimales, 4)
                var d = lire(s, fin + 1, gardees)
                for _ in gardees..<4 { d *= 10 }
                valeur += d
                fin += 1 + decimales
            }
        }
        return (valeur, fin, decimales)
    }

    /// « 3 x » right before `i`: how many.
    private static func quantite(_ s: Texte, _ i: Int) -> Int64 {
        func recule(_ k0: Int) -> Int {
            var k = k0
            while k > 0 && espace(s[k - 1]) { k -= 1 }
            return k
        }
        var k = recule(i)
        guard k > 0, "xX×*@".contains(s[k - 1]) else { return 1 }
        k = recule(k - 1)
        var d = k
        while d > 0 && chiffre(s[d - 1]) { d -= 1 }
        let n = k - d
        if n == 0 || n > 4 || (d > 0 && !espace(s[d - 1])) { return 1 }
        return lire(s, d, n)
    }

    /// The amount written on a line (its markers already off): the last one with
    /// a currency, else a number that ends the line or a signed one that starts it.
    private static func montant(_ s: Texte) -> Montant? {
        var mieux: Montant?
        var i = 0
        while i < s.count {
            if !chiffre(s[i]) { i += 1; continue }
            guard let n = nombre(s, i) else { i += chiffres(s, i); continue }
            let debut = i
            var fin = n.fin
            i = n.fin

            // The currency, before…
            var devise: Devise?
            var gauche = debut
            let pres = gauche > 0 && espace(s[gauche - 1]) ? gauche - 1 : gauche
            func apresChiffre(_ k: Int) -> Bool { s[0..<k].last { !espace($0) }.map(chiffre) ?? false }
            if pres > 0 {
                if let sym = symbole(s[pres - 1]) {
                    let mot = motAvant(s, pres - 1)
                    if !apresChiffre(pres - 1) {
                        let de = sym == .dollar ? dollarsDe(mot) : nil
                        devise = de ?? sym
                        gauche = pres - 1 - (de != nil ? mot.count : 0)
                    }
                } else {
                    let mot = motAvant(s, pres)
                    if mot.count == 3, let code = codes[mot.lowercased()], !apresChiffre(pres - mot.count) {
                        devise = code
                        gauche = pres - mot.count
                    }
                }
            }
            // … or after.
            if devise == nil {
                let j = fin < s.count && espace(s[fin]) ? fin + 1 : fin
                if j < s.count, let sym = symbole(s[j]) {
                    devise = sym
                    fin = j + 1
                    if sym == .dollar {
                        let k = fin < s.count && espace(s[fin]) ? fin + 1 : fin
                        let mot = motA(s, k)
                        if let de = dollarsDe(mot) {
                            devise = de
                            fin = k + mot.count
                        }
                    }
                } else {
                    let mot = motA(s, j)
                    if let code = codes[mot.lowercased()] {
                        devise = code
                        fin = j + mot.count
                    }
                }
            }

            // A sign stuck to it, with nothing stuck before the sign.
            var signe: Int64?
            if gauche > 0 && (moins(s[gauche - 1]) || s[gauche - 1] == "+") {
                if gauche > 1 && !espace(s[gauche - 2]) && !"(:=".contains(s[gauche - 2]) { continue }
                signe = s[gauche - 1] == "+" ? 1 : -1
                gauche -= 1
            } else if gauche > 0 {
                let p = s[gauche - 1]
                let heure = p == ":" && gauche > 1 && chiffre(s[gauche - 2])
                let fois = "xX×@".contains(p) && quantite(s, gauche) > 1
                if heure || !(espace(p) || fois || ":(=*~\"«".contains(p)) { continue }
            }
            // « 20h », « 2 % », « 1/2 », « 514-555 » are not amounts.
            if fin < s.count {
                let c = s[fin]
                if c.isLetter || c.isNumber || "%°:".contains(c) { continue }
                if devise == nil && (c == "/" || moins(c)) { continue }
            }
            if let r = s[fin...].first(where: { !espace($0) }), r == "%" || r == "°" { continue }
            if devise == nil {
                let finit = s[fin...].allSatisfy { espace($0) || ".,;!)*".contains($0) }
                var a = gauche
                while a > 0 && (espace(s[a - 1]) || ":.=".contains(s[a - 1])) { a -= 1 }
                let commence = gauche == 0 && signe != nil
                if !(finit || commence) || pasDeLArgent.contains(motAvant(s, a).lowercased()) || apresChiffre(gauche) { continue }
                if mieux?.devise != nil { continue }
            }
            mieux = Montant(valeur: n.valeur * (signe ?? 1) * quantite(s, gauche), devise: devise,
                            sur: devise != nil || signe != nil || n.decimales == 2)
        }
        return mieux
    }

    private static func titre(_ l: String) -> Bool {
        let n = l.prefix { $0 == "#" }.count
        return (1...6).contains(n) && l.dropFirst(n).hasPrefix(" ")
    }

    /// The text after « Total = », if this is a total line.
    private static func valeurTotal(_ l: String) -> String? {
        let x = l.rogne
        guard x.prefix(5).lowercased() == "total" else { return nil }
        let r = String(x.dropFirst(5)).rogneDebut
        return r.hasPrefix("=") ? String(r.dropFirst()).rogne : nil
    }

    /// Whether a line is a total kept up to date (shown in the accent color).
    static func estTotal(_ l: String) -> Bool { valeurTotal(l) != nil }

    private static func lignesDe(_ texte: String) -> [String] { texte.components(separatedBy: "\n") }

    private static func listes(_ texte: String) -> [Liste] {
        var out: [Liste] = []
        var l = Liste(debut: 0)
        for (i, brut) in lignesDe(texte).enumerated() {
            let propre = brut.rogne
            if estTotal(propre) {
                l.total = i
                out.append(l)
                l = Liste(debut: i + 1)
                continue
            }
            if titre(propre) || (propre.count >= 3 && propre.allSatisfy { $0 == "-" }) {
                out.append(l)
                l = Liste(debut: i + 1)
                continue
            }
            // Hashtags at the end don't count.
            var mots = propre.components(separatedBy: " ")
            while let m = mots.last, m.isEmpty || (m.hasPrefix("#") && m.count > 1) { mots.removeLast() }
            let ecrit = mots.joined(separator: " ")
            if ecrit.isEmpty { continue }
            l.ecrites += 1
            if ecrit.contains("](") || ecrit.contains("://") { continue }
            // The line's marker: a checkbox, a number, a bullet (or a sign).
            var s = Texte(ecrit)
            var marque: Character?
            if s.count > 1, espace(s[1]), moins(s[0]) || "+*•".contains(s[0]) {
                marque = s[0]
                s.removeFirst(2)
                if s.count >= 3, s[0] == "[", s[2] == "]" {
                    marque = nil
                    s.removeFirst(3)
                }
            } else {
                let n = chiffres(s, 0)
                if (1...2).contains(n), n + 1 < s.count, s[n] == "." || s[n] == ")", espace(s[n + 1]) { s.removeFirst(n + 2) }
            }
            while let c = s.first, espace(c) { s.removeFirst() }
            guard var m = montant(s) else { continue }
            let plus = marque == "+" || s[0] == "+"
            l.signee = l.signee || plus
            m.sur = m.sur || plus
            // « - Rabais -20 »: its own sign wins over the bullet.
            l.lignes.append(Ligne(no: i, montant: m, puceMoins: (marque.map(moins) ?? false) && m.valeur > 0))
        }
        out.append(l)
        return out
    }

    /// « Total = 1 020,50 $ »: one sum per currency. Bare numbers follow the
    /// list's main one, a bare $ is Canadian when the list also says CAD.
    private static func ligne(_ l: Liste, _ anglais: Bool) -> String {
        let cad = l.lignes.contains { $0.montant.devise == .cad }
        func propre(_ m: Montant) -> Devise? { m.devise == .dollar && cad ? .cad : m.devise }
        var compte: [Devise: Int] = [:]
        for x in l.lignes { if let d = propre(x.montant) { compte[d, default: 0] += 1 } }
        let principale = compte.min { $0.value != $1.value ? $0.value > $1.value : $0.key.rawValue < $1.key.rawValue }?.key
        var sommes: [Int: Int64] = [:]
        for x in l.lignes {
            let v = x.puceMoins && l.signee ? -x.montant.valeur : x.montant.valeur
            sommes[(propre(x.montant) ?? principale)?.rawValue ?? -1, default: 0] += v
        }
        return "Total = " + sommes.sorted { $0.key < $1.key }.map { argent($0.value, Devise(rawValue: $0.key), anglais) }.joined(separator: " + ")
    }

    /// « 1 020,50 $ » or « $1,020.50 ».
    private static func argent(_ valeur: Int64, _ devise: Devise?, _ anglais: Bool) -> String {
        let cents = (abs(valeur) + 50) / 100
        let entier = String(cents / 100)
        var n = ""
        for (i, c) in entier.enumerated() {
            if i > 0 && (entier.count - i) % 3 == 0 { n += anglais ? "," : "\u{a0}" }
            n.append(c)
        }
        if cents % 100 != 0 { n += (anglais ? "." : ",") + deuxChiffres(Int(cents % 100)) }
        let signe = valeur < 0 && cents > 0 ? "-" : ""
        let sym: String
        switch devise {
        case nil: return signe + n
        case .dollar: sym = "$"
        case .eur: sym = "€"
        case .gbp: sym = "£"
        case let d?: return "\(signe)\(n)\u{a0}\("\(d)".uppercased())"
        }
        return anglais ? signe + sym + n : "\(signe)\(n)\u{a0}\(sym)"
    }

    /// How an existing total is written (so two devices in two languages agree); nil when it could be either.
    private static func ecritEnAnglais(_ valeur: String) -> Bool? {
        let v = Texte(valeur.rognerDebut("-"))
        if (v.first.flatMap(symbole)) != nil || v.contains(".") { return true }
        let groupe = v.indices.contains { v[$0] == "\u{a0}" && chiffres(v, $0 + 1) > 0 }
        if groupe || v.contains(where: { symbole($0) != nil }) { return false }
        guard let k = v.firstIndex(of: ",") else { return nil }
        return chiffres(v, k + 1) == 3
    }

    /// The list worth a total: several amounts, none added up yet. Returns its first line, for `ajouter`.
    static func proposer(_ texte: String) -> Int? {
        listes(texte).first { l in
            l.total == nil && l.lignes.count >= 2
                && (l.lignes.filter(\.montant.sur).count >= 2 || l.lignes.count * 3 >= l.ecrites * 2)
        }?.debut
    }

    /// The list the Σ button adds up, for `ajouter`: the cursor's, else the one `proposer` would pick,
    /// else any list with an amount. Asked for by hand, so a « Non merci » doesn't count. Nil: no amount
    /// left without a total (the desktop's `to_add`).
    static func aAdditionner(_ texte: String, _ ligne: Int) -> Int? {
        let toutes = listes(texte)
        func ouverte(_ l: Liste) -> Bool { l.total == nil && !l.lignes.isEmpty }
        let ici = toutes.last { $0.debut <= ligne }.flatMap { ouverte($0) ? $0 : nil }
        if let ici, ici.lignes.count >= 2 { return ici.debut }
        return proposer(texte) ?? (ici ?? toutes.first(where: ouverte))?.debut
    }

    /// The lines already counted in a total: a bullet there is part of the sum (« - 20 »), not a task to be.
    static func comptees(_ texte: String) -> Set<Int> {
        Set(listes(texte).filter { $0.total != nil }.flatMap { $0.lignes.map(\.no) })
    }

    /// What `proposer`'s list adds up to (for the question).
    static func apercu(_ texte: String, _ debut: Int, _ anglais: Bool) -> String {
        listes(texte).first { $0.debut == debut }.map { String(ligne($0, anglais).dropFirst("Total = ".count)) } ?? ""
    }

    /// Puts a total under the list that starts at line `debut`, after an empty line
    /// to go on. Returns the text and that empty line's number.
    static func ajouter(_ texte: String, _ debut: Int, _ anglais: Bool) -> (String, Int)? {
        guard let l = listes(texte).first(where: { $0.debut == debut && $0.total == nil }), let derniere = l.lignes.last?.no else { return nil }
        var ls = lignesDe(texte)
        if derniere + 1 >= ls.count || !ls[derniere + 1].estBlanc { ls.insert("", at: derniere + 1) }
        ls.insert(ligne(l, anglais), at: derniere + 2)
        if derniere + 3 < ls.count, !ls[derniere + 3].estBlanc { ls.insert("", at: derniere + 3) }
        return (ls.joined(separator: "\n"), derniere + 1)
    }

    /// Brings every total up to date, each with an empty line above it. Nil when nothing changes.
    static func rafraichir(_ texte: String, _ anglais: Bool) -> String? {
        var ls = lignesDe(texte)
        for l in listes(texte).reversed() {
            guard let la = l.total, !l.lignes.isEmpty else { continue }
            ls[la] = ligne(l, valeurTotal(ls[la]).flatMap(ecritEnAnglais) ?? anglais)
            if la > 0 && !ls[la - 1].estBlanc { ls.insert("", at: la) }
        }
        let nouveau = ls.joined(separator: "\n")
        return nouveau == texte ? nil : nouveau
    }
}
