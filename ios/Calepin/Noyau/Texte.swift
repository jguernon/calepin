import Foundation

/// Text as UTF-16 code units, like a Kotlin `String` (and an `NSString`, so
/// the ranges go straight to UIKit's `NSRange`). The character tests are
/// Kotlin's (`Char.isLetterOrDigit`, `isWhitespace`…): the analyses then
/// find exactly what the Android app finds, at the same offsets.
struct U16 {
    let u: [UInt16]

    init(_ s: String) { u = Array(s.utf16) }

    var count: Int { u.count }
    subscript(i: Int) -> UInt16 { u[i] }

    /// The text between two UTF-16 offsets.
    func sub(_ debut: Int, _ fin: Int) -> String {
        let a = max(0, min(debut, u.count)), b = max(a, min(fin, u.count))
        return String(decoding: u[a..<b], as: UTF16.self)
    }

    func sub(_ debut: Int) -> String { sub(debut, u.count) }
}

enum Car {
    private static func scalaire(_ c: UInt16) -> Unicode.Scalar? { Unicode.Scalar(UInt32(c)) }

    static func estLettre(_ c: UInt16) -> Bool {
        guard let s = scalaire(c) else { return false }
        switch s.properties.generalCategory {
        case .uppercaseLetter, .lowercaseLetter, .titlecaseLetter, .modifierLetter, .otherLetter: return true
        default: return false
        }
    }

    static func estChiffre(_ c: UInt16) -> Bool {
        guard let s = scalaire(c) else { return false }
        return s.properties.generalCategory == .decimalNumber
    }

    static func estLettreOuChiffre(_ c: UInt16) -> Bool { estLettre(c) || estChiffre(c) }

    /// Kotlin's `Char.isWhitespace()`: Java's whitespace or a space separator (Zs, Zl, Zp).
    static func estBlanc(_ c: UInt16) -> Bool {
        if c == 9 || c == 10 || c == 11 || c == 12 || c == 13 || (0x1C...0x1F).contains(c) { return true }
        guard let s = scalaire(c) else { return false }
        switch s.properties.generalCategory {
        case .spaceSeparator, .lineSeparator, .paragraphSeparator: return true
        default: return false
        }
    }

    static func estMinuscule(_ c: UInt16) -> Bool { scalaire(c)?.properties.isLowercase ?? false }
    static func estMajuscule(_ c: UInt16) -> Bool { scalaire(c)?.properties.isUppercase ?? false }
    static func estAsciiChiffre(_ c: UInt16) -> Bool { c >= 48 && c <= 57 }

    static func de(_ s: String) -> UInt16 { s.utf16.first! }
}

extension String {
    /// UTF-16 length (Kotlin's `String.length`).
    var longueur: Int { utf16.count }

    func commencePar(_ p: String) -> Bool { hasPrefix(p) }

    /// Kotlin's `trimStart(vararg chars)`.
    func rognerDebut(_ cars: String) -> String {
        let set = Set(cars.unicodeScalars)
        var s = Substring(self)
        while let f = s.unicodeScalars.first, set.contains(f) { s = Substring(s.unicodeScalars.dropFirst()) }
        return String(s)
    }

    /// Kotlin's `trimEnd(vararg chars)`.
    func rognerFin(_ cars: String) -> String {
        let set = Set(cars.unicodeScalars)
        var v = String.UnicodeScalarView(unicodeScalars)
        while let l = v.last, set.contains(l) { v.removeLast() }
        return String(v)
    }

    /// Kotlin's `trim()` (whitespace, Kotlin's definition).
    var rogne: String {
        let a = U16(self)
        var i = 0, j = a.count
        while i < j && Car.estBlanc(a[i]) { i += 1 }
        while j > i && Car.estBlanc(a[j - 1]) { j -= 1 }
        return a.sub(i, j)
    }

    var rogneDebut: String {
        let a = U16(self)
        var i = 0
        while i < a.count && Car.estBlanc(a[i]) { i += 1 }
        return a.sub(i)
    }

    var rogneFin: String {
        let a = U16(self)
        var j = a.count
        while j > 0 && Car.estBlanc(a[j - 1]) { j -= 1 }
        return a.sub(0, j)
    }

    var estBlanc: Bool { rogne.isEmpty }

    /// The first [n] code points, then « … » if cut (Kotlin's `take` on code points).
    func prefixe(_ n: Int) -> String { String(unicodeScalars.prefix(n)) }
}

/// "%02d"
func deuxChiffres(_ n: Int) -> String { n < 10 && n >= 0 ? "0\(n)" : "\(n)" }
