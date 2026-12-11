import Compression
import Foundation

/// Export and import (the desktop's `export` / `import_export`, Android's
/// `Echange`): a .zip with `calepin-export.json`
/// ({"calepin_export":1,"notes":[…],"images":[…]}) and the original pictures
/// as `images/<id>.png`. Newer wins, nothing duplicated.
enum Echange {
    static func exporter(_ m: Magasin) throws -> (Data, Int) {
        let notes = m.notes() + m.corbeille()
        let images = m.toutesImages()
        var z = Zip.Ecrivain()
        for i in images {
            guard let d = try? Data(contentsOf: m.cheminOriginal(i.id)) else { continue }
            z.ajouter("images/\(i.id).png", d)
        }
        let json: [String: Any] = ["calepin_export": 1, "notes": notes.map(Json.note), "images": images.map(Json.image)]
        let d = try JSONSerialization.data(withJSONObject: json, options: [.prettyPrinted, .withoutEscapingSlashes])
        z.ajouter("calepin-export.json", d)
        return (z.fin(), notes.count)
    }

    /// Reads a Calepin export .zip: (notes applied, notes skipped).
    static func importer(_ m: Magasin, _ zip: Data) throws -> (Int, Int) {
        var json: Data?
        var images: [String: Data] = [:]
        for (nom, d) in try Zip.lire(zip) {
            let court = nom.split(separator: "/").last.map(String.init) ?? nom
            if nom.hasSuffix("calepin-export.json") {
                json = d
            } else if nom.contains("images/") && court.hasSuffix(".png") {
                images[String(court.dropLast(4))] = d
            }
        }
        guard let j = json else { throw ErreurCalepin("calepin-export.json absent") }
        let o = try Json.objet(j)
        var appliquees = 0, sautees = 0
        for n in o["notes"] as? [[String: Any]] ?? [] {
            if let note = try? Json.note(n), m.fusionnerNote(note) { appliquees += 1 } else { sautees += 1 }
        }
        for i in o["images"] as? [[String: Any]] ?? [] {
            if let info = try? Json.image(i) { m.appliquerImage(info, images[info.id]) }
        }
        return (appliquees, sautees)
    }
}

/// A small .zip writer (stored entries) and reader (stored or deflated):
/// enough for Calepin's exports, the desktop's and Android's.
enum Zip {
    private static let tableCrc: [UInt32] = (0..<256).map { n -> UInt32 in
        var c = UInt32(n)
        for _ in 0..<8 { c = c & 1 != 0 ? 0xEDB8_8320 ^ (c >> 1) : c >> 1 }
        return c
    }

    static func crc32(_ d: Data) -> UInt32 {
        var c: UInt32 = 0xFFFF_FFFF
        for b in d { c = tableCrc[Int((c ^ UInt32(b)) & 0xff)] ^ (c >> 8) }
        return c ^ 0xFFFF_FFFF
    }

    struct Ecrivain {
        private var corps = Data()
        private var central = Data()
        private var n = 0

        private static func u16(_ v: Int, _ d: inout Data) { var x = UInt16(truncatingIfNeeded: v).littleEndian; d.append(Data(bytes: &x, count: 2)) }
        private static func u32(_ v: UInt32, _ d: inout Data) { var x = v.littleEndian; d.append(Data(bytes: &x, count: 4)) }

        mutating func ajouter(_ nom: String, _ d: Data) {
            let n8 = Data(nom.utf8)
            let crc = Zip.crc32(d)
            let decalage = UInt32(corps.count)
            Self.u32(0x0403_4b50, &corps); Self.u16(20, &corps); Self.u16(0x0800, &corps); Self.u16(0, &corps)
            Self.u16(0, &corps); Self.u16(0x21, &corps)
            Self.u32(crc, &corps); Self.u32(UInt32(d.count), &corps); Self.u32(UInt32(d.count), &corps)
            Self.u16(n8.count, &corps); Self.u16(0, &corps)
            corps.append(n8); corps.append(d)
            Self.u32(0x0201_4b50, &central); Self.u16(20, &central); Self.u16(20, &central); Self.u16(0x0800, &central)
            Self.u16(0, &central); Self.u16(0, &central); Self.u16(0x21, &central)
            Self.u32(crc, &central); Self.u32(UInt32(d.count), &central); Self.u32(UInt32(d.count), &central)
            Self.u16(n8.count, &central); Self.u16(0, &central); Self.u16(0, &central); Self.u16(0, &central); Self.u16(0, &central)
            Self.u32(0, &central); Self.u32(decalage, &central)
            central.append(n8)
            n += 1
        }

        mutating func fin() -> Data {
            var out = corps
            let debutCentral = UInt32(out.count)
            out.append(central)
            Self.u32(0x0605_4b50, &out); Self.u16(0, &out); Self.u16(0, &out); Self.u16(n, &out); Self.u16(n, &out)
            Self.u32(UInt32(central.count), &out); Self.u32(debutCentral, &out); Self.u16(0, &out)
            return out
        }
    }

    private static func lu16(_ d: [UInt8], _ i: Int) -> Int { Int(d[i]) | Int(d[i + 1]) << 8 }
    private static func lu32(_ d: [UInt8], _ i: Int) -> Int { lu16(d, i) | lu16(d, i + 2) << 16 }

    /// Every file of a .zip (from its central directory).
    static func lire(_ data: Data) throws -> [(String, Data)] {
        let d = [UInt8](data)
        guard d.count >= 22 else { throw ErreurCalepin("zip trop court") }
        var fin = -1
        var i = d.count - 22
        while i >= max(0, d.count - 65_557) {
            if lu32(d, i) == 0x0605_4b50 { fin = i; break }
            i -= 1
        }
        guard fin >= 0 else { throw ErreurCalepin("zip illisible") }
        let nombre = lu16(d, fin + 10)
        var p = lu32(d, fin + 16)
        var out: [(String, Data)] = []
        for _ in 0..<nombre {
            guard p + 46 <= d.count, lu32(d, p) == 0x0201_4b50 else { throw ErreurCalepin("zip abîmé") }
            let methode = lu16(d, p + 10)
            let taille = lu32(d, p + 20), brute = lu32(d, p + 24)
            let ln = lu16(d, p + 28), lx = lu16(d, p + 30), lc = lu16(d, p + 32)
            let local = lu32(d, p + 42)
            let nom = String(decoding: d[(p + 46)..<(p + 46 + ln)], as: UTF8.self)
            p += 46 + ln + lx + lc
            guard local + 30 <= d.count else { continue }
            let debut = local + 30 + lu16(d, local + 26) + lu16(d, local + 28)
            guard debut + taille <= d.count, !nom.hasSuffix("/") else { continue }
            let comprime = Data(d[debut..<(debut + taille)])
            switch methode {
            case 0: out.append((nom, comprime))
            case 8: out.append((nom, try gonfler(comprime, brute)))
            default: continue
            }
        }
        return out
    }

    /// Raw DEFLATE (COMPRESSION_ZLIB is raw deflate, as in zip entries).
    private static func gonfler(_ d: Data, _ taille: Int) throws -> Data {
        if taille == 0 { return Data() }
        var out = Data(count: taille)
        let n = out.withUnsafeMutableBytes { o in
            d.withUnsafeBytes { i in
                compression_decode_buffer(o.bindMemory(to: UInt8.self).baseAddress!, taille,
                                          i.bindMemory(to: UInt8.self).baseAddress!, d.count, nil, COMPRESSION_ZLIB)
            }
        }
        guard n == taille else { throw ErreurCalepin("zip : décompression") }
        return out
    }
}
