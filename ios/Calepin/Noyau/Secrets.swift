import CryptoKit
import Foundation

/// Credentials inside notes (port of Android's Secrets.kt, the desktop's
/// src/secrets.rs): things that look like passwords (the user is asked to
/// confirm, then they are hidden), usernames and email addresses (shown with
/// a copy button). Only fingerprints of the user's answers are stored with
/// the note, never a second copy of the secret. Ranges are UTF-16 offsets.
enum Secrets {
    enum Genre { case motDePasse, utilisateur, courriel }

    struct Identifiant: Equatable {
        let debut: Int
        let fin: Int
        let valeur: String
        let genre: Genre
        let etiquete: Bool
    }

    private static let etiquettesMdp = [
        "mot de passe", "mot-de-passe", "motdepasse", "password", "passwd", "passcode", "pwd", "mdp", "pass", "pw",
        "nip", "pin", "secret", "token", "jeton", "clé", "key", "code", "code d'accès", "code d’accès", "access code",
        "code secret", "passphrase", "phrase de passe",
    ]
    private static let etiquettesUtil = [
        "username", "user name", "utilisateur", "nom d'utilisateur", "nom d’utilisateur", "usager", "identifiant",
        "login", "user", "compte", "account", "id", "user id", "no client", "numéro de client", "client",
    ]

    /// A short, stable fingerprint of a value (SHA-256, hex, 16 chars): same as the desktop's.
    static func empreinte(_ valeur: String) -> String {
        SHA256.hash(data: Data(valeur.utf8)).prefix(8).map { String(format: "%02x", $0) }.joined()
    }

    private static func octets(_ s: String) -> Int { s.utf8.count }

    static func estCourriel(_ t: String) -> Bool {
        let u = U16(t)
        guard let at = u.u.firstIndex(of: Car.de("@")) else { return false }
        let user = u.sub(0, at)
        let domaine = u.sub(at + 1)
        let permis = Set("@._%+-".utf16)
        return !user.isEmpty && !domaine.hasPrefix(".") && domaine.contains(".") && !domaine.hasSuffix(".")
            && u.u.allSatisfy { Car.estLettreOuChiffre($0) || permis.contains($0) }
    }

    private static func classes(_ t: String) -> Int {
        let u = t.utf16
        let bas = u.contains(where: Car.estMinuscule)
        let haut = u.contains(where: Car.estMajuscule)
        let chiffre = u.contains(where: Car.estAsciiChiffre)
        let symbole = u.contains { !Car.estLettreOuChiffre($0) }
        return [bas, haut, chiffre, symbole].filter { $0 }.count
    }

    /// Whether an unlabeled token looks like a password.
    private static func ressembleMotDePasse(_ t: String) -> Bool {
        let n = t.unicodeScalars.count
        if !(8...64).contains(n) || t.contains("://") || t.hasPrefix("#") || t.hasPrefix("/") || t.hasPrefix("~") { return false }
        if estCourriel(t) || t.hasPrefix("calepin:") || t.hasPrefix("![") || t.hasPrefix("[") { return false }
        // Dates, times, phone numbers, version numbers, amounts.
        let neutres = Set("-./:,()+$€ ".utf16)
        if t.utf16.allSatisfy({ Car.estAsciiChiffre($0) || neutres.contains($0) }) { return false }
        let c = classes(t)
        let chiffres = t.utf16.filter(Car.estAsciiChiffre).count
        return (c >= 3 && chiffres >= 1) || (c == 2 && n >= 12 && chiffres >= 2 && t.utf16.contains(where: Car.estLettre))
    }

    /// Trims punctuation around a token: the inner [start, end) offsets.
    private static func rogner(_ tok: String) -> (Int, Int) {
        let debut = tok.longueur - tok.rognerDebut("(\"'«[<").longueur
        let interieur = U16(tok).sub(debut)
        let fin = debut + interieur.rognerFin(".,;)\"'»]>:").longueur
        return (debut, max(fin, debut))
    }

    /// The label before a value on a line ("Mot de passe : xyz"), and where the value starts.
    private static func etiquette(_ ligne: String) -> (Genre, Int)? {
        let bas = ligne.lowercased()
        let ub = U16(bas)
        guard let sep = ub.u.firstIndex(where: { $0 == Car.de(":") || $0 == Car.de("=") }) else { return nil }
        let label = ub.sub(0, sep).rogne.rognerDebut("-*• ").rogne
        // Offsets must match `ligne`: only when lowercasing kept the lengths.
        if octets(label) > 24 || bas.longueur != ligne.longueur || octets(bas) != octets(ligne) { return nil }
        let genre: Genre
        if etiquettesMdp.contains(where: { label == $0 || label.hasSuffix(" " + $0) }) {
            genre = .motDePasse
        } else if etiquettesUtil.contains(where: { label == $0 || label.hasSuffix(" " + $0) }) {
            genre = .utilisateur
        } else {
            return nil
        }
        let reste = U16(ligne).sub(sep + 1)
        let saut = reste.longueur - reste.rogneDebut.longueur
        return (genre, sep + 1 + saut)
    }

    /// All credentials found in a note.
    static func detecter(_ texte: String) -> [Identifiant] {
        var out: [Identifiant] = []
        var debutLigne = 0
        for ligne in Analyse.decoupeInclusive(texte) {
            let corps = ligne.rognerFin("\n\r")
            let uc = U16(corps)
            var etiquetee: Range<Int>? = nil
            if let (genre, at) = etiquette(corps) {
                let v = uc.sub(at)
                let uv = U16(v)
                let len = uv.u.firstIndex(where: Car.estBlanc) ?? uv.count
                let (s, e) = rogner(uv.sub(0, len))
                if e > s {
                    let valeur = uv.sub(s, e)
                    let g: Genre = estCourriel(valeur) ? .courriel : genre
                    let d = debutLigne + at + s
                    etiquetee = d..<(debutLigne + at + e)
                    out.append(Identifiant(debut: d, fin: debutLigne + at + e, valeur: valeur, genre: g, etiquete: true))
                }
            }
            // Tokens split on each whitespace character (like Rust's split(char::is_whitespace)).
            var pos = 0
            var i = 0
            while i <= uc.count {
                if i == uc.count || Car.estBlanc(uc[i]) {
                    let tok = uc.sub(pos, i)
                    let debutTok = pos
                    pos = i + 1
                    if !tok.isEmpty {
                        let (s, e) = rogner(tok)
                        if e > s {
                            let valeur = U16(tok).sub(s, e)
                            let d = debutLigne + debutTok + s
                            let f = debutLigne + debutTok + e
                            let chevauche = etiquetee.map { $0.lowerBound < f && d < $0.upperBound } ?? false
                            if !chevauche {
                                if estCourriel(valeur) {
                                    out.append(Identifiant(debut: d, fin: f, valeur: valeur, genre: .courriel, etiquete: false))
                                } else if ressembleMotDePasse(valeur) {
                                    out.append(Identifiant(debut: d, fin: f, valeur: valeur, genre: .motDePasse, etiquete: false))
                                }
                            }
                        }
                    }
                }
                i += 1
            }
            debutLigne += ligne.longueur
        }
        return out
    }

    /// The note's body with its confirmed passwords replaced by dots (previews).
    static func masquer(_ corps: String, _ oui: [String]) -> String {
        var u = Array(corps.utf16)
        let points = Array("••••••••".utf16)
        for c in detecter(corps).filter({ $0.genre == .motDePasse && oui.contains(empreinte($0.valeur)) }).sorted(by: { $0.debut > $1.debut }) {
            u.replaceSubrange(c.debut..<c.fin, with: points)
        }
        return String(decoding: u, as: UTF16.self)
    }
}
