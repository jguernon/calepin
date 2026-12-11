import CryptoKit
import Foundation

/// A sync "vault" (port of `Vault` in the desktop's src/sync.rs and of
/// Android's Coffre.kt): a random 120-bit secret shown as a code like
/// `K7QM-9X2P-…` (6 groups of 4, Crockford base32). From it every device
/// derives, with the same SHA-256 labels:
/// - the vault id in URLs (`calepin/vault/v1`, 16 bytes, hex);
/// - the beacon id (`calepin/beacon/v1`, 12 bytes, hex);
/// - the AES-256-GCM key (`calepin/key/v1`).
/// A sealed blob is base64(nonce 12 bytes ‖ ciphertext ‖ 16-byte tag).
struct Coffre {
    static let alphabet = Array("0123456789ABCDEFGHJKMNPQRSTVWXYZ")
    static let longueur = 15

    let secret: [UInt8]

    init(_ secret: [UInt8]) throws {
        guard secret.count == Coffre.longueur else { throw ErreurCalepin("secret de \(secret.count) octets") }
        self.secret = secret
    }

    static func generer() -> Coffre {
        var b = [UInt8](repeating: 0, count: longueur)
        _ = SecRandomCopyBytes(kSecRandomDefault, longueur, &b)
        return try! Coffre(b)
    }

    /// The code to type on another device: 120 bits → 24 characters of 5 bits.
    func code() -> String {
        var car: [Character] = []
        for i in 0..<24 {
            var v = 0
            for k in 0..<5 {
                let bit = i * 5 + k
                v = (v << 1) | Int((secret[bit / 8] >> (7 - UInt8(bit % 8))) & 1)
            }
            car.append(Coffre.alphabet[v])
        }
        return stride(from: 0, to: 24, by: 4).map { String(car[$0..<$0 + 4]) }.joined(separator: "-")
    }

    private func sha(_ etiquette: String) -> [UInt8] {
        var h = SHA256()
        h.update(data: Data(etiquette.utf8))
        h.update(data: Data(secret))
        return Array(h.finalize())
    }

    /// The id in URLs (a hash: the secret never travels).
    func idCoffre() -> String { Coffre.hex(Array(sha("calepin/vault/v1").prefix(16))) }

    /// What the desktop's beacons carry (the iPhone sends none, kept for the tests).
    func idBalise() -> String { Coffre.hex(Array(sha("calepin/beacon/v1").prefix(12))) }

    private var cle: SymmetricKey { SymmetricKey(data: sha("calepin/key/v1")) }

    func sceller(_ clair: Data) throws -> String {
        try sceller(clair, nonce: AES.GCM.Nonce())
    }

    func sceller(_ clair: Data, nonce: AES.GCM.Nonce) throws -> String {
        let boite = try AES.GCM.seal(clair, using: cle, nonce: nonce)
        guard let tout = boite.combined else { throw ErreurCalepin("chiffrement") }
        return tout.base64EncodedString()
    }

    /// Opens a sealed blob; throws on a wrong code or a damaged blob.
    func ouvrir(_ blob: String) throws -> Data {
        guard let brut = Data(base64Encoded: blob.trimmingCharacters(in: .whitespacesAndNewlines)) else { throw ErreurCalepin("base64") }
        guard brut.count >= 12 + 16 else { throw ErreurCalepin("short blob") }
        do {
            return try AES.GCM.open(AES.GCM.SealedBox(combined: brut), using: cle)
        } catch {
            throw ErreurCalepin("mauvais code")
        }
    }

    /// Parses a typed code; tolerant of case, spaces, O/0 and I/L/1 (and of
    /// an old `@relay` suffix, ignored). Throws with a French message (as the desktop).
    static func lire(_ code: String) throws -> Coffre {
        let partie = code.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: "@", omittingEmptySubsequences: false).first.map(String.init) ?? ""
        var bits: [Int] = []
        for brut in partie {
            let haut = brut.uppercased()
            var c = haut.count == 1 ? Character(haut) : brut
            if c == "O" { c = "0" } else if c == "I" || c == "L" { c = "1" }
            if c == "-" || c.isWhitespace { continue }
            guard let v = alphabet.firstIndex(of: c) else { throw ErreurCalepin("caractère invalide « \(c) »") }
            bits.append(v)
        }
        guard bits.count == 24 else { throw ErreurCalepin("le code doit avoir 24 caractères (il en a \(bits.count))") }
        var secret = [UInt8](repeating: 0, count: longueur)
        for (i, v) in bits.enumerated() {
            for k in 0..<5 where (v >> (4 - k)) & 1 == 1 {
                let bit = i * 5 + k
                secret[bit / 8] |= 1 << (7 - UInt8(bit % 8))
            }
        }
        return try Coffre(secret)
    }

    static func hex(_ b: [UInt8]) -> String { b.map { String(format: "%02x", $0) }.joined() }

    /// `host` or `host:port` → the base URL (the desktop's `url_of`).
    static func url(_ adresse: String) -> String {
        var a = adresse.trimmingCharacters(in: .whitespacesAndNewlines)
        while a.hasSuffix("/") { a.removeLast() }
        if a.hasPrefix("http://") { a = String(a.dropFirst(7)) }
        var aPort = false
        if let k = a.lastIndex(of: ":") {
            let p = a[a.index(after: k)...]
            aPort = !p.isEmpty && p.allSatisfy { $0.isASCII && $0.isNumber } && !a[..<k].hasSuffix("]")
        }
        return aPort ? "http://\(a)" : "http://\(a):\(Synchro.portService)"
    }
}
