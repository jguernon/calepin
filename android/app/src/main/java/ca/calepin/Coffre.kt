package ca.calepin

import java.math.BigInteger
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * A sync "vault" (port of `Vault` in the desktop's src/sync.rs): a random
 * 120-bit secret shown as a code like `K7QM-9X2P-…` (6 groups of 4, Crockford
 * base32). From it every device derives, with the same SHA-256 labels:
 * - the vault id in URLs (`calepin/vault/v1`, 16 bytes, hex);
 * - the beacon id on the network (`calepin/beacon/v1`, 12 bytes, hex);
 * - the AES-256-GCM key (`calepin/key/v1`).
 * A sealed blob is base64(nonce 12 bytes ‖ ciphertext ‖ 16-byte tag).
 */
class Coffre(val secret: ByteArray) {
    init {
        require(secret.size == LONGUEUR)
    }

    /** The code to type on another device. */
    fun code(): String {
        val bits = BigInteger(1, secret)
        val car = (23 downTo 0).map { i -> ALPHABET[bits.shiftRight(i * 5).toInt() and 31] }
        return car.chunked(4).joinToString("-") { it.joinToString("") }
    }

    /** The id in URLs (a hash: the secret never travels). */
    fun idCoffre(): String = hex(sha("calepin/vault/v1").copyOf(16))

    /** What the beacons carry: another hash, so a listener can't even ask for the records. */
    fun idBalise(): String = hex(sha("calepin/beacon/v1").copyOf(12))

    private fun cle() = SecretKeySpec(sha("calepin/key/v1"), "AES")

    private fun sha(etiquette: String): ByteArray {
        val d = MessageDigest.getInstance("SHA-256")
        d.update(etiquette.toByteArray(Charsets.UTF_8))
        d.update(secret)
        return d.digest()
    }

    fun sceller(clair: ByteArray): String {
        val nonce = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, cle(), GCMParameterSpec(128, nonce))
        return Base64.getEncoder().encodeToString(nonce + c.doFinal(clair))
    }

    /** Opens a sealed blob; throws on a wrong code or a damaged blob. */
    fun ouvrir(blob: String): ByteArray {
        val brut = Base64.getDecoder().decode(blob.trim())
        require(brut.size >= 12 + 16) { "short blob" }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, cle(), GCMParameterSpec(128, brut, 0, 12))
        return c.doFinal(brut, 12, brut.size - 12)
    }

    companion object {
        const val ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
        const val LONGUEUR = 15

        fun generer(): Coffre = Coffre(ByteArray(LONGUEUR).also { SecureRandom().nextBytes(it) })

        /**
         * Parses a typed code; tolerant of case, spaces, O/0 and I/L/1 (and of
         * an old `@relay` suffix, ignored). Throws with a French message (as the desktop).
         */
        fun lire(code: String): Coffre {
            val partie = code.trim().substringBefore('@')
            var bits = BigInteger.ZERO
            var n = 0
            for (brut in partie) {
                val c = when (val u = brut.uppercaseChar()) {
                    'O' -> '0'
                    'I', 'L' -> '1'
                    else -> u
                }
                if (c == '-' || c.isWhitespace()) continue
                val v = ALPHABET.indexOf(c)
                require(v >= 0) { "caractère invalide « $c »" }
                bits = bits.shiftLeft(5).or(BigInteger.valueOf(v.toLong()))
                n++
            }
            require(n == 24) { "le code doit avoir 24 caractères (il en a $n)" }
            val secret = ByteArray(LONGUEUR) { i -> bits.shiftRight(8 * (LONGUEUR - 1 - i)).toInt().toByte() }
            return Coffre(secret)
        }

        fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it.toInt() and 0xff) }

        /** `host` or `host:port` → the base URL (the desktop's `url_of`). */
        fun url(adresse: String): String {
            var a = adresse.trim().trimEnd('/')
            a = a.removePrefix("http://")
            val k = a.lastIndexOf(':')
            val aPort = k >= 0 && a.substring(k + 1).let { p -> p.isNotEmpty() && p.all { it in '0'..'9' } } && !a.substring(0, k).endsWith(']')
            return if (aPort) "http://$a" else "http://$a:${Synchro.PORT_SERVICE}"
        }
    }
}
