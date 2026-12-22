package app.zodyvel.zkeystore

import android.security.keystore.KeyGenParameterSpec
import java.io.InputStream
import java.io.OutputStream
import java.security.Key
import java.security.KeyStoreSpi
import java.security.Provider
import java.security.Security
import java.security.cert.Certificate
import java.util.Collections
import java.util.Date
import java.util.Enumeration
import javax.crypto.KeyGeneratorSpi
import javax.crypto.SecretKey
import java.security.SecureRandom
import java.security.spec.AlgorithmParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Robolectric'te "AndroidKeyStore" sağlayıcısı yoktur. Bu sahte sağlayıcı Vault'un kullandığı yolu (KeyStore.getKey,
 * KeyGenerator + KeyGenParameterSpec) bellekte karşılar; AES-GCM şifrelemeyi gerçek JCE yapar.
 */
object FakeAndroidKeyStore {
    private const val NAME = "AndroidKeyStore"
    val keys: MutableMap<String, SecretKey> = java.util.concurrent.ConcurrentHashMap()

    class Store : KeyStoreSpi() {
        override fun engineGetKey(alias: String, password: CharArray?): Key? = keys[alias]
        override fun engineGetCertificateChain(alias: String?): Array<Certificate>? = null
        override fun engineGetCertificate(alias: String?): Certificate? = null
        override fun engineGetCreationDate(alias: String?): Date? = null
        override fun engineSetKeyEntry(alias: String, key: Key, password: CharArray?, chain: Array<out Certificate>?) {
            keys[alias] = key as SecretKey
        }
        override fun engineSetKeyEntry(alias: String?, key: ByteArray?, chain: Array<out Certificate>?) = throw UnsupportedOperationException()
        override fun engineSetCertificateEntry(alias: String?, cert: Certificate?) = throw UnsupportedOperationException()
        override fun engineDeleteEntry(alias: String) {
            keys.remove(alias)
        }
        override fun engineAliases(): Enumeration<String> = Collections.enumeration(keys.keys.toList())
        override fun engineContainsAlias(alias: String): Boolean = keys.containsKey(alias)
        override fun engineSize(): Int = keys.size
        override fun engineIsKeyEntry(alias: String): Boolean = keys.containsKey(alias)
        override fun engineIsCertificateEntry(alias: String?): Boolean = false
        override fun engineGetCertificateAlias(cert: Certificate?): String? = null
        override fun engineStore(stream: OutputStream?, password: CharArray?) {}
        override fun engineLoad(stream: InputStream?, password: CharArray?) {}
    }

    class Gen : KeyGeneratorSpi() {
        private var alias: String? = null
        private var size = 256
        override fun engineInit(random: SecureRandom?) = throw UnsupportedOperationException()
        override fun engineInit(params: AlgorithmParameterSpec?, random: SecureRandom?) {
            val spec = params as KeyGenParameterSpec
            alias = spec.keystoreAlias
            size = spec.keySize
        }
        override fun engineInit(keysize: Int, random: SecureRandom?) = throw UnsupportedOperationException()
        override fun engineGenerateKey(): SecretKey {
            val raw = ByteArray(size / 8)
            SecureRandom().nextBytes(raw)
            val k = SecretKeySpec(raw, "AES")
            keys[alias!!] = k
            return k
        }
    }

    class Prov : Provider(NAME, 1.0, "fake AndroidKeyStore for unit tests") {
        init {
            put("KeyStore.$NAME", Store::class.java.name)
            put("KeyGenerator.AES", Gen::class.java.name)
        }
    }

    fun install() {
        keys.clear()
        Security.removeProvider(NAME)
        Security.insertProviderAt(Prov(), 1)
    }

    fun uninstall() {
        keys.clear()
        Security.removeProvider(NAME)
    }
}
