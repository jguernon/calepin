import Foundation

/// Text analysis of a note (port of Android's Analyse.kt, itself the
/// desktop's src/analysis.rs): hashtags, word count, checkbox tasks, loose
/// bullet lists that could become tasks. Ranges are UTF-16 offsets.
enum Analyse {

    // MARK: hashtags

    private static func estCarTag(_ c: UInt16) -> Bool {
        Car.estLettreOuChiffre(c) || c == Car.de("_") || c == Car.de("-") || c == Car.de("/")
    }

    /// Characters after which a `#` starts a word.
    private static let avantMot = Set("([{,;:!?\"'«".utf16)

    /// A hashtag: its range (including `#`) and its name (without `#`).
    struct Tag: Equatable {
        let debut: Int
        let fin: Int
        let nom: String
    }

    /// All hashtags of a text (`#` at the start of a word, letters/digits/`_-/`,
    /// at least one letter). `# Title`, `#123`, `a#b` and URL fragments are not.
    static func tags(_ texte: String) -> [Tag] {
        let t = U16(texte)
        var out: [Tag] = []
        var i = 0
        let diese = Car.de("#")
        while i < t.count {
            if t[i] == diese {
                let debutMot = i == 0 || Car.estBlanc(t[i - 1]) || avantMot.contains(t[i - 1])
                if debutMot {
                    var j = i + 1
                    while j < t.count && estCarTag(t[j]) { j += 1 }
                    let len = j - (i + 1)
                    let nom = t.sub(i + 1, j).rognerFin("-/_")
                    if !nom.isEmpty && nom.utf16.contains(where: Car.estLettre) {
                        out.append(Tag(debut: i, fin: i + 1 + nom.longueur, nom: nom))
                        i += 1 + len
                        continue
                    }
                }
            }
            i += 1
        }
        return out
    }

    /// The distinct hashtags of a text, lowercased, sorted.
    static func hashtags(_ texte: String) -> [String] {
        Array(Set(tags(texte).map { $0.nom.lowercased() })).sorted { $0.utf16.lexicographicallyPrecedes($1.utf16) }
    }

    // MARK: words

    /// Words in a text (runs between ASCII blanks, as Java's `\\s+`, containing a letter or a digit).
    static func mots(_ texte: String) -> Int {
        let t = U16(texte)
        var n = 0, dansMot = false, compte = false
        for c in t.u {
            if c == 32 || (9...13).contains(c) {
                if dansMot && compte { n += 1 }
                dansMot = false
                compte = false
            } else {
                dansMot = true
                if Car.estLettreOuChiffre(c) { compte = true }
            }
        }
        if dansMot && compte { n += 1 }
        return n
    }

    // MARK: tasks

    /// A checkbox task: `- [ ] text` or `- [x] text`, `ligne` 0-based.
    struct Tache: Equatable, Hashable {
        let ligne: Int
        let faite: Bool
        let texte: String
    }

    private static func caseACocher(_ ligne: String) -> (Bool, String)? {
        var t = ligne.rogneDebut
        if t.hasPrefix("- ") || t.hasPrefix("* ") || t.hasPrefix("+ ") {
            t = U16(t).sub(2)
        } else {
            return nil
        }
        if t.hasPrefix("[ ]") { return (false, U16(t).sub(3).rogne) }
        if t.hasPrefix("[x]") || t.hasPrefix("[X]") { return (true, U16(t).sub(3).rogne) }
        return nil
    }

    /// The list's preview (the desktop's `preview_line`): the first line of real text,
    /// not the title again, not a task, a picture, a rule or a line of hashtags only.
    static func apercuLigne(_ titreAffiche: String, _ corps: String) -> String {
        func norme(_ t: String) -> String {
            var s = Substring(t)
            while let c = s.first, "#-* ".contains(c) { s = s.dropFirst() }
            var r = String(s).trimmingCharacters(in: .whitespaces)
            while r.hasSuffix("…") { r.removeLast() }
            return r.lowercased()
        }
        let tete = norme(titreAffiche)
        for l in lignes(corps) {
            let t = l.trimmingCharacters(in: .whitespaces)
            if t.isEmpty || caseACocher(l) != nil { continue }
            if t.hasPrefix("![") && t.contains("](calepin:") { continue }
            if t.allSatisfy({ "-_=*\u{2063}".contains($0) }) { continue }
            let n = norme(t)
            if n.isEmpty || (!tete.isEmpty && (n == tete || n.hasPrefix(tete) && tete.count >= 40)) { continue }
            let mots = t.split(whereSeparator: { $0.isWhitespace })
            if !mots.isEmpty && mots.allSatisfy({ $0.hasPrefix("#") && $0.count > 1 }) { continue }
            var r = Substring(t)
            while let c = r.first, c == "#" || c == " " { r = r.dropFirst() }
            return String(r.prefix(140))
        }
        return ""
    }

    /// Lines like Rust's `str::lines()`: split on \n, a trailing \r dropped, no last empty line.
    static func lignes(_ texte: String) -> [String] {
        if texte.isEmpty { return [] }
        var l = decoupe(texte).map { s -> String in
            var x = s
            if x.utf16.last == 13 { x = U16(x).sub(0, x.longueur - 1) }
            return x
        }
        if texte.utf16.last == 10 { l.removeLast() }
        return l
    }

    /// Splits on "\n" (UTF-16 level: "\r\n" stays "\r" + "\n").
    private static func decoupe(_ texte: String) -> [String] {
        let t = U16(texte)
        var out: [String] = []
        var debut = 0
        for (i, c) in t.u.enumerated() where c == 10 {
            out.append(t.sub(debut, i))
            debut = i + 1
        }
        out.append(t.sub(debut))
        return out
    }

    /// All checkbox tasks of a note, in order.
    static func taches(_ texte: String) -> [Tache] {
        lignes(texte).enumerated().compactMap { i, l in
            caseACocher(l).map { Tache(ligne: i, faite: $0.0, texte: $0.1) }
        }
    }

    /// Flips the checkbox on `ligne` (unchanged when the line is not a task).
    static func basculer(_ texte: String, _ ligne: Int) -> String { cocher(texte, ligne, nil) }

    /// Sets the checkbox on `ligne` to `faite` (or flips it when nil).
    static func cocher(_ texte: String, _ ligne: Int, _ faite: Bool?) -> String {
        var sb = ""
        for (i, l) in decoupeInclusive(texte).enumerated() {
            if i == ligne, let c = caseACocher(l.hasSuffix("\n") ? U16(l).sub(0, l.longueur - 1) : l) {
                let etait = c.0
                let maintenant = faite ?? !etait
                if maintenant != etait {
                    let (de, vers) = etait ? ("[x]", "[ ]") : ("[ ]", "[x]")
                    if etait && l.contains("[X]") {
                        sb += remplacerPremier(l, "[X]", vers)
                    } else {
                        sb += remplacerPremier(l, de, vers)
                    }
                    continue
                }
            }
            sb += l
        }
        return sb
    }

    static func remplacerPremier(_ s: String, _ de: String, _ vers: String) -> String {
        guard let r = s.range(of: de) else { return s }
        return s.replacingCharacters(in: r, with: vers)
    }

    /// Sends the task on `ligne`, with what is indented under it, below the last
    /// task of its list: same section, same level (the desktop's `task_to_bottom`).
    /// Unchanged when already there.
    static func tacheAuBas(_ texte: String, _ ligne: Int) -> String {
        let l = texte.components(separatedBy: "\n")
        func retrait(_ s: String) -> Int { s.longueur - s.rogneDebut.longueur }
        func estTache(_ s: String) -> Bool { caseACocher(s) != nil }
        guard l.indices.contains(ligne), estTache(l[ligne]) else { return texte }
        let sien = retrait(l[ligne])
        func finBloc(_ de: Int) -> Int { ((de + 1)..<max(l.count, de + 1)).first { l[$0].estBlanc || retrait(l[$0]) <= sien } ?? l.count }
        let fin = finBloc(ligne)
        var j = fin, cible = -1
        while j < l.count {
            let s = l[j]
            if titreMd(s) != nil || s.rogne == "---" || (!s.estBlanc && retrait(s) < sien) { break }
            if retrait(s) == sien && estTache(s) {
                j = finBloc(j)
                cible = j
            } else {
                j += 1
            }
        }
        if cible < 0 { return texte }
        return (l[..<ligne] + l[fin..<cible] + l[ligne..<fin] + l[cible...]).joined(separator: "\n")
    }

    /// Like Rust's `split_inclusive('\n')`.
    static func decoupeInclusive(_ texte: String) -> [String] {
        let t = U16(texte)
        var out: [String] = []
        var debut = 0
        for (i, c) in t.u.enumerated() where c == 10 {
            out.append(t.sub(debut, i + 1))
            debut = i + 1
        }
        if debut < t.count { out.append(t.sub(debut)) }
        return out
    }

    private static let marques = ["[]", "☐", "□", "->", "=>", "→", "•", "◦", "▪", "‣", "·", "-", "*", "+", "–", "—", ">"]

    /// Loose bullet markers people type: the item text, or nil. Checkboxes are not loose bullets.
    private static func puceLibre(_ ligne: String) -> String? {
        let t = ligne.rogneDebut
        if caseACocher(t) != nil { return nil }
        for m in marques where t.hasPrefix(m) {
            let r = U16(t).sub(m.longueur).rogneDebut
            if !r.isEmpty && (m != "-" || !r.hasPrefix("-")) { return r }
        }
        if t.hasPrefix("o ") {
            let r = U16(t).sub(2).rogneDebut
            return r.isEmpty ? nil : r
        }
        // "1. item", "1) item", "a) item", "a. item"
        let u = U16(t)
        var k = 0
        func alnum(_ c: UInt16) -> Bool { (c >= 48 && c <= 57) || (c >= 97 && c <= 122) || (c >= 65 && c <= 90) }
        while k < u.count && alnum(u[k]) { k += 1 }
        let tete = u.sub(0, k)
        if !tete.isEmpty && k <= 3 && (tete.utf16.allSatisfy(Car.estAsciiChiffre) || k == 1) {
            let r = u.sub(k)
            for s in [". ", ") ", "- "] where r.hasPrefix(s) {
                let x = U16(r).sub(s.longueur).rogneDebut
                return x.isEmpty ? nil : x
            }
        }
        return nil
    }

    /// Runs of at least two consecutive loose bullet lines (0-based, end exclusive).
    static func suitesDePuces(_ texte: String) -> [Range<Int>] {
        var runs: [Range<Int>] = []
        var debut: Int? = nil
        let l = lignes(texte)
        for (i, ligne) in l.enumerated() {
            let puce = puceLibre(ligne) != nil
            if puce && debut == nil {
                debut = i
            } else if !puce, let d = debut {
                if i - d >= 2 { runs.append(d..<i) }
                debut = nil
            }
        }
        if let d = debut, l.count - d >= 2 { runs.append(d..<l.count) }
        return runs
    }

    /// Turns the loose bullet lines in `lignes` into `- [ ] item`, keeping the indentation.
    static func pucesEnTaches(_ texte: String, _ lignes: Range<Int>) -> String {
        var sb = ""
        for (i, l) in decoupeInclusive(texte).enumerated() {
            if lignes.contains(i) {
                let aNl = l.hasSuffix("\n")
                let corps = aNl ? U16(l).sub(0, l.longueur - 1) : l
                if let item = puceLibre(corps) {
                    let u = U16(corps)
                    var k = 0
                    while k < u.count && Car.estBlanc(u[k]) { k += 1 }
                    sb += u.sub(0, k) + "- [ ] " + item.rogneFin + (aNl ? "\n" : "")
                    continue
                }
            }
            sb += l
        }
        return sb
    }

    /// The list button: lines turned into `- [ ] item` tasks (the desktop's `make_tasks`). The `choisi`
    /// lines (`premiere` to `derniere`); otherwise the note's loose bullets; otherwise the paragraph at
    /// `premiere`, or a first checkbox on that empty line. Returns the text, and the line of that new
    /// checkbox. Nil: nothing to turn.
    static func mettreEnTaches(_ texte: String, _ premiere: Int, _ derniere: Int, choisi: Bool) -> (String, Int?)? {
        var l = texte.components(separatedBy: "\n")
        guard l.indices.contains(premiere) else { return nil }
        let comptees = Totaux.comptees(texte)
        func arret(_ s: String) -> Bool {
            let t = s.rogne
            return t.isEmpty || titreMd(s) != nil || (t.count >= 3 && t.allSatisfy { $0 == "-" }) || Totaux.estTotal(s)
        }
        func item(_ i: Int) -> (Int, String)? {
            guard l.indices.contains(i) else { return nil }
            let s = l[i], t = s.rogne
            // « - 20 » in a total is a minus; « Épicerie : » is the list's title.
            let signe = (t.first.map { "-+−–".contains($0) } ?? false) && comptees.contains(i)
            if arret(s) || caseACocher(s) != nil || t.hasPrefix("![") || t.hasSuffix(":") || signe { return nil }
            if t.split(whereSeparator: { $0.isWhitespace }).allSatisfy({ $0.hasPrefix("#") && $0.count > 1 }) { return nil }
            return (i, (puceLibre(s) ?? t).rogneFin)
        }
        var trouves = choisi ? (premiere...max(premiere, derniere)).compactMap(item) : suitesDePuces(texte).flatMap { $0.compactMap(item) }
        if !choisi && trouves.isEmpty {
            if l[premiere].rogne.isEmpty {
                l[premiere] = "- [ ] "
                return (l.joined(separator: "\n"), premiere)
            }
            let haut = (0..<premiere).last { arret(l[$0]) }.map { $0 + 1 } ?? 0
            let bas = (premiere + 1..<max(l.count, premiere + 1)).first { arret(l[$0]) } ?? l.count
            trouves = (haut..<bas).compactMap(item)
        }
        if trouves.isEmpty { return nil }
        for (i, t) in trouves { l[i] = String(l[i].prefix { $0.isWhitespace }) + "- [ ] " + t }
        return (l.joined(separator: "\n"), nil)
    }

    /// A list that is already tasks keeps growing as tasks: a line typed right
    /// under a checkbox that starts with a simple bullet (-, *, +, •) and has
    /// some text becomes `- [ ] text` (same indentation). Called when the line
    /// is finished (Return). Nil: leave it. Same as the desktop's continue_tasks.
    static func continuerTaches(_ precedente: String, _ ligne: String) -> String? {
        guard caseACocher(precedente) != nil, caseACocher(ligne) == nil else { return nil }
        let u = U16(ligne)
        var k = 0
        while k < u.count && Car.estBlanc(u[k]) { k += 1 }
        let retrait = u.sub(0, k)
        let t = u.sub(k)
        guard let m = ["-", "*", "+", "•"].first(where: { t.hasPrefix($0) }) else { return nil }
        let reste = U16(t).sub(m.longueur)
        // "- item", but not "---" (a rule) nor "-5" (a number).
        let r = U16(reste)
        guard r.count > 0, Car.estBlanc(r[0]) else { return nil }
        let item = reste.rogne
        guard !item.isEmpty else { return nil }
        return retrait + "- [ ] " + item
    }

    /// Return typed at `position` (UTF-16) in `texte`: the line before it, if
    /// [continuerTaches] turns it into a task, as (its UTF-16 range, new text).
    static func avantRetour(_ texte: String, _ position: Int) -> (NSRange, String)? {
        let ns = texte as NSString
        guard position > 0, position <= ns.length else { return nil }
        let debut = ns.range(of: "\n", options: .backwards, range: NSRange(location: 0, length: position)).location
        guard debut != NSNotFound else { return nil }
        let ligne = NSRange(location: debut + 1, length: position - debut - 1)
        let debutPrec = ns.range(of: "\n", options: .backwards, range: NSRange(location: 0, length: debut)).location
        let prec = debutPrec == NSNotFound ? 0 : debutPrec + 1
        let precedente = ns.substring(with: NSRange(location: prec, length: debut - prec))
        guard let nouvelle = continuerTaches(precedente, ns.substring(with: ligne)) else { return nil }
        return (ligne, nouvelle)
    }

    // MARK: topics (the desktop's sections)

    /// A topic of a note: its title, its lines (0-based, end excluded), its hashtags.
    struct Section: Equatable {
        let titre: String
        var lignes: Range<Int>
        var tags: [String]
        var mots: Int
    }

    private static func titreMd(_ ligne: String) -> String? {
        let t = ligne.rogneDebut
        let n = t.prefix { $0 == "#" }.count
        guard (1...6).contains(n), t.count > n, t[t.index(t.startIndex, offsetBy: n)] == " " else { return nil }
        return String(t.dropFirst(n)).rogne
    }

    private static let vides: Set<String> = [
        "alors", "aussi", "autre", "avec", "avoir", "bien", "cela", "cette", "comme", "dans", "demain", "depuis", "donc", "elle", "elles",
        "encore", "entre", "être", "faire", "fait", "faut", "leur", "leurs", "mais", "même", "moins", "nous", "notre", "pour", "plus",
        "quand", "quel", "quelle", "sans", "sont", "sous", "tous", "tout", "toute", "très", "vers", "votre", "vous", "était", "aujourd",
        "about", "after", "also", "before", "been", "from", "have", "into", "just", "like", "more", "only", "over", "should", "some",
        "than", "that", "their", "them", "then", "there", "these", "they", "this", "today", "tomorrow", "very", "were", "what", "when",
        "will", "with", "would", "your",
    ]

    /// The content words, roughly stemmed (lower case, 6 letters, no plural s/x).
    private static func racines(_ texte: String) -> Set<String> {
        var out = Set<String>()
        var mot = ""
        func fin() {
            let w = mot.lowercased()
            mot = ""
            guard w.unicodeScalars.count >= 4, !w.allSatisfy({ $0.isASCII && $0.isNumber }), !vides.contains(w) else { return }
            var r = w
            while let d = r.last, d == "s" || d == "x" { r.removeLast() }
            out.insert(String(r.unicodeScalars.prefix(6)))
        }
        for c in texte {
            if c.isLetter || c.isNumber { mot.append(c) } else { fin() }
        }
        fin()
        return out
    }

    /// A line that reads as the title of what follows ("Souper de Noël", "Épicerie :").
    private static func ligneTitre(_ ligne: String) -> Bool {
        let t = ligne.rogne
        if t.isEmpty { return false }
        if titreMd(t) != nil { return true }
        if caseACocher(t) != nil || puceLibre(t) != nil || t.hasPrefix("#") { return false }
        let mots = t.split(whereSeparator: \.isWhitespace).count
        guard let d = t.last else { return false }
        return mots <= 6 && t.unicodeScalars.count <= 50 && !".!?,;".contains(d)
    }

    /// The topics of a note: same rules as the desktop's `analysis::sections`.
    static func sections(_ texte: String) -> [Section] {
        let ls = lignes(texte)
        var bornes = ls.indices.filter { titreMd(ls[$0]) != nil }
        let parTitres = bornes.count >= 2
        if !parTitres {
            bornes = []
            var dansBloc = false
            for (i, l) in ls.enumerated() {
                let vide = l.estBlanc
                let lf = l.rogneFin
                let ouvre = !vide && dansBloc && (titreMd(l) != nil || (lf.hasSuffix(":") && ligneTitre(lf.rognerFin(":"))))
                // A total belongs to the amounts above it.
                if (!vide && !dansBloc) || ouvre, !Totaux.estTotal(l) { bornes.append(i) }
                dansBloc = !vide
            }
        }
        if bornes.isEmpty { return [] }
        if parTitres && bornes[0] != 0 && ls[0..<bornes[0]].contains(where: { !$0.estBlanc }) { bornes.insert(0, at: 0) }
        let brut: [Section] = bornes.enumerated().map { k, s in
            let e = k + 1 < bornes.count ? bornes[k + 1] : ls.count
            let corps = ls[s..<e].joined(separator: "\n")
            return Section(titre: titreMd(ls[s]) ?? titreCourt(corps), lignes: s..<e, tags: hashtags(corps), mots: mots(corps))
        }
        if parTitres { return brut }
        var fus: [Section] = []
        var racinesSujet = Set<String>()
        for s in brut {
            let r = racines(ls[s.lignes].joined(separator: "\n"))
            var nouveau = true
            if let cur = fus.last {
                let partageTag = s.tags.contains { cur.tags.contains($0) }
                let autresTags = !s.tags.isEmpty && !cur.tags.isEmpty && !partageTag
                let communs = r.intersection(racinesSujet).count
                let titre = s.lignes.count > 1 && ligneTitre(ls[s.lignes.lowerBound]) && communs == 0 && !partageTag
                let sansLien = !partageTag && communs == 0 && r.count >= 6 && racinesSujet.count >= 6
                nouveau = autresTags || titre || sansLien
            }
            if nouveau {
                racinesSujet = r
                fus.append(s)
            } else {
                racinesSujet.formUnion(r)
                var cur = fus.removeLast()
                cur.lignes = cur.lignes.lowerBound..<s.lignes.upperBound
                cur.mots += s.mots
                for t in s.tags where !cur.tags.contains(t) { cur.tags.append(t) }
                fus.append(cur)
            }
        }
        return fus
    }

    /// Several topics, each with a few words: suggest splitting (the desktop's `split_suggestion`).
    static func suggestionSeparer(_ texte: String) -> [Section]? {
        let s = sections(texte)
        return s.count >= 2 && s.allSatisfy({ $0.mots >= 2 }) ? s : nil
    }

    /// The scissors on a selection (the desktop's `cut_out`): its lines (`premiere` to `derniere`,
    /// blank edges left out) as a topic to cut out of the note. Nil when nothing would be cut, or
    /// when the whole note would leave.
    static func decouper(_ texte: String, _ premiere: Int, _ derniere: Int) -> Section? {
        let ls = lignes(texte)
        func pleine(_ i: Int) -> Bool { ls.indices.contains(i) && !ls[i].estBlanc }
        guard derniere >= premiere, let debut = (premiere...derniere).first(where: pleine),
              let fin = (premiere...derniere).last(where: pleine).map({ $0 + 1 }) else { return nil }
        if ls.indices.filter(pleine).allSatisfy({ (debut..<fin).contains($0) }) { return nil }
        let corps = ls[debut..<fin].joined(separator: "\n")
        return Section(titre: titreCourt(corps), lignes: debut..<fin, tags: hashtags(corps), mots: mots(corps))
    }

    /// A topic's lines as a new note's text.
    static func texteSection(_ texte: String, _ l: Range<Int>) -> String {
        let ls = lignes(texte)
        return ls[l.clamped(to: 0..<ls.count)].joined(separator: "\n").rogne
    }

    /// The note without one topic's lines.
    static func sansSection(_ texte: String, _ l: Range<Int>) -> String {
        lignes(texte).enumerated().filter { !l.contains($0.offset) }.map(\.element).joined(separator: "\n").rogneFin
    }

    /// Where notes with these hashtags usually live (the desktop's `folder_for_tags`).
    static func dossierPourTags(_ notes: [(String, [String])], _ tags: [String]) -> String? {
        var score: [String: Int] = [:]
        for (dossier, nt) in notes where !dossier.isEmpty {
            let n = tags.filter { nt.contains($0) }.count
            if n > 0 { score[dossier, default: 0] += n }
        }
        return score.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.first?.key
    }

    // MARK: open loops (the desktop's open_loops)

    enum Genre { case promesse, attente, question }

    /// Something promised, awaited or asked in free text, still open (no ✓ at the end of its line).
    struct Boucle: Equatable {
        let ligne: Int
        let genre: Genre
        let texte: String
        let personne: String?
    }

    static let boucleFermee = " ✓"

    private static let promesses = [
        "je dois ", "il faut que je ", "faut que je ", "j'ai promis", "je lui ai promis", "je vais lui ", "je vais leur ",
        "je vais te ", "je vais vous ", "je vais rappeler", "je vais appeler", "je vais envoyer", "je vais vérifier", "je vais demander",
        "je vais écrire", "je vais confirmer", "je vais répondre", "je lui reviens", "je te reviens", "je vous reviens",
        "à vérifier", "à confirmer", "à rappeler", "à suivre",
        "i need to ", "i have to ", "i must ", "i promised", "i'll get back", "i'll send", "i'll call", "i'll check", "i'll ask",
        "i'll email", "i'll write", "i'll confirm", "i owe ", "to follow up", "follow up with", "to confirm", "to double-check",
    ]
    private static let attentes = [
        "doit me revenir", "doit me rappeler", "doit me répondre", "doit m'envoyer", "doit me confirmer", "doit me dire", "doivent me ",
        "doit nous revenir", "doit nous répondre", "j'attends ", "attendre la réponse", "attendre le retour",
        "pas encore de réponse", "pas de nouvelles", "pas eu de nouvelles", "waiting for", "waiting on", "will get back to me",
        "should get back to me", "to get back to me", "to hear back", "haven't heard", "owes me",
    ]
    private static let pasDesGens: Set<String> = [
        "Je", "J", "Il", "Elle", "On", "Nous", "Vous", "Ils", "Elles", "Le", "La", "Les", "Un", "Une", "Des", "Ce", "Ça", "Ca", "Cette",
        "Mon", "Ma", "Mes", "Ton", "Ta", "Son", "Sa", "Si", "Et", "Mais", "Pour", "Pas", "Est", "Faut", "Demain", "Aujourd", "Hier",
        "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche", "Janvier", "Février", "Mars", "Avril", "Mai", "Juin",
        "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre", "I", "The", "A", "An", "We", "You", "He", "She", "They", "It",
        "My", "Our", "To", "Need", "Waiting", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "Today",
        "Tomorrow", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
        "December", "OK", "TODO", "TBD", "Qui", "Quoi", "Quand", "Où", "Comment", "Pourquoi", "Tout", "Tous", "Plus", "Admin", "Create",
        "Est-ce", "Mettre", "Demandes", "Demander", "Au", "Aux", "Du", "De", "En", "Par", "Sur", "Avec", "Dans",
    ]
    private static let verbesSujet: Set<String> = ["doit", "doivent", "va", "vont", "devait", "a", "should", "will", "owes", "has", "must"]

    /// Words of a text: runs of letters, digits and the given extra characters.
    private static func motsDe(_ s: String, _ extra: Set<Character>) -> [String] {
        var out: [String] = []
        var m = ""
        for c in s {
            if c.isLetter || c.isNumber || extra.contains(c) { m.append(c) } else if !m.isEmpty { out.append(m); m = "" }
        }
        if !m.isEmpty { out.append(m) }
        return out
    }

    private static func personne(_ texte: String) -> String? {
        let mots = motsDe(texte, ["-", "'"])
        for (i, w) in mots.enumerated() {
            guard w.count >= 2, i > 0 || (mots.count > 1 && verbesSujet.contains(mots[1].lowercased())) else { continue }
            guard let f = w.first, f.isUppercase, w.dropFirst().allSatisfy({ $0.isLowercase || $0 == "-" }), !pasDesGens.contains(w) else { continue }
            return w
        }
        return nil
    }

    /// The open loops of a note, in order (the desktop's `open_loops`).
    static func boucles(_ texte: String) -> [Boucle] {
        let toutes = lignes(texte)
        var out: [Boucle] = []
        for (i, brut) in toutes.enumerated() {
            let t = brut.rogne
            if t.isEmpty || caseACocher(t) != nil || titreMd(t) != nil || t.hasPrefix("![") || t.hasPrefix("#") { continue }
            if t.hasSuffix("✓") || t.hasSuffix("✔") || t.hasSuffix("✔\u{FE0F}") { continue }
            let corps = (puceLibre(t) ?? t).rogne
            if corps.hasPrefix("|") || corps.contains("<br") || corps.contains("](") || corps.unicodeScalars.count > 160 { continue }
            let haut = corps.uppercased()
            if ["FAIT", "DONE", "OK ", "RÉGLÉ", "REGLE"].contains(where: { haut.hasPrefix($0) })
                || ["PASS", "MOT DE PASSE", "PWD"].contains(where: { haut.contains($0) }) { continue }
            let bas = " " + corps.lowercased().replacingOccurrences(of: "’", with: "'")
            func a(_ l: [String]) -> Bool { l.contains { bas.contains(" " + $0) || bas.contains("," + $0) } }
            let genre: Genre
            if a(attentes) {
                genre = .attente
            } else if a(promesses) {
                genre = .promesse
            } else if corps.hasSuffix("?"),
                      (3...16).contains(corps.split(whereSeparator: \.isWhitespace).count),
                      !corps.contains("://"),
                      ![" vous ", " votre ", " vos ", "voulez", "avez-vous", "pouvez", "pouvons", " you ", " your "].contains(where: { bas.contains($0) }),
                      i + 1 >= toutes.count || toutes[i + 1].estBlanc || toutes[i + 1].rogneFin.hasSuffix("?") {
                genre = .question
            } else {
                continue
            }
            out.append(Boucle(ligne: i, genre: genre, texte: corps, personne: personne(corps)))
        }
        return out
    }

    /// Closes a loop: « ✓ » at the end of its line.
    static func fermerBoucle(_ texte: String, _ ligne: Int) -> String {
        var ls = texte.components(separatedBy: "\n")
        if ls.indices.contains(ligne) { ls[ligne] = ls[ligne].rogneFin + boucleFermee }
        return ls.joined(separator: "\n")
    }

    /// Another note seems to answer a loop: same person (when there is one) and shared words.
    static func repondABoucle(_ b: Boucle, _ autre: String) -> Bool {
        let miennes = racines(b.texte)
        if miennes.isEmpty { return false }
        let leurs = racines(autre)
        let dePersonne = b.personne.map { racines($0) } ?? []
        let communes = miennes.filter { leurs.contains($0) && !dePersonne.contains($0) }.count
        if let p = b.personne { return motsDe(autre, ["-"]).contains(p) && communes >= 1 }
        return communes >= 2
    }

    // MARK: titles

    private static func titreCourt(_ texte: String) -> String {
        let premiere = lignes(texte).map { $0.rogne }.first { !$0.isEmpty } ?? ""
        var p = premiere.rognerDebut("#-* ")
        // A task's box is not part of its title.
        if let b = ["[ ]", "[x]", "[X]"].first(where: { p.hasPrefix($0) }) { p = String(p.dropFirst(b.count)).rognerDebut(" ") }
        let n = p.unicodeScalars.count
        return n > 48 ? p.prefixe(48) + "…" : p
    }

    /// The title of a note: its explicit title, else its first non-empty line.
    static func titreAffiche(_ titre: String, _ corps: String) -> String {
        titre.estBlanc ? titreCourt(corps) : titre.rogne
    }

    /// The image id of a `![…](calepin:<id>)` line.
    static func idImage(_ ligne: String) -> String? {
        let t = ligne.rogne
        guard t.hasPrefix("![") else { return nil }
        let rest = U16(t).sub(2)
        guard let close = rest.range(of: "](calepin:") else { return nil }
        let apres = String(rest[close.upperBound...])
        guard apres.hasSuffix(")") else { return nil }
        let id = String(apres.dropLast())
        let ok = !id.isEmpty && id.unicodeScalars.allSatisfy { c in
            ("0"..."9").contains(c) || ("a"..."f").contains(c) || ("A"..."F").contains(c) || c == "-"
        }
        return ok ? id : nil
    }
}
