package app.zodyvel.zkeystore

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class VaultTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()

    @Before fun setUp() = FakeAndroidKeyStore.install()
    @After fun tearDown() = FakeAndroidKeyStore.uninstall()

    @Test fun wrapUnwrapRoundTrip() {
        val plain = "noise-özel-anahtar-0123456789".toByteArray(Charsets.UTF_8)
        val raw = Vault.wrap(plain)
        assertArrayEquals(plain, Vault.unwrap(raw))
    }

    @Test fun wrappedBytesAreCiphertextWithIvAndTag() {
        val plain = ByteArray(40) { 7 }
        val raw = Vault.wrap(plain)
        // 12 bayt IV + gövde + 16 bayt GCM etiketi
        assertEquals(12 + plain.size + 16, raw.size)
        assertFalse(raw.copyOfRange(12, 12 + plain.size).contentEquals(plain))
    }

    @Test fun eachWrapUsesFreshIv() {
        val plain = ByteArray(16) { 1 }
        val a = Vault.wrap(plain)
        val b = Vault.wrap(plain)
        assertFalse(a.copyOfRange(0, 12).contentEquals(b.copyOfRange(0, 12)))
        assertFalse(a.contentEquals(b))
    }

    @Test fun wrapKeyIsCreatedOnceAndReused() {
        Vault.wrap(byteArrayOf(1))
        val first = FakeAndroidKeyStore.keys[Vault.WRAP_ALIAS]
        Vault.wrap(byteArrayOf(2))
        assertTrue(first === FakeAndroidKeyStore.keys[Vault.WRAP_ALIAS])
        assertEquals(1, FakeAndroidKeyStore.keys.size)
    }

    @Test fun tamperedCiphertextIsRejected() {
        val raw = Vault.wrap("gizli".toByteArray())
        raw[raw.size - 1] = (raw[raw.size - 1].toInt() xor 1).toByte()
        try {
            Vault.unwrap(raw)
            fail("GCM etiketi bozuk veri reddedilmeli")
        } catch (e: java.security.GeneralSecurityException) {
        }
    }

    @Test fun tamperedIvIsRejected() {
        val raw = Vault.wrap("gizli".toByteArray())
        raw[0] = (raw[0].toInt() xor 1).toByte()
        try {
            Vault.unwrap(raw)
            fail("IV değişince çözme başarısız olmalı")
        } catch (e: java.security.GeneralSecurityException) {
        }
    }

    @Test fun tooShortInputIsRejected() {
        try {
            Vault.unwrap(ByteArray(12))
            fail()
        } catch (e: IllegalArgumentException) {
        }
    }

    @Test fun otherKeyCannotDecrypt() {
        val raw = Vault.wrap("gizli".toByteArray())
        FakeAndroidKeyStore.keys.clear() // anahtar kaybı (ör. Keystore sıfırlandı)
        try {
            Vault.unwrap(raw)
            fail()
        } catch (e: java.security.GeneralSecurityException) {
        }
    }

    @Test fun hexRoundTrip() {
        val b = byteArrayOf(0, 1, 15, 16, 127, -128, -1)
        assertEquals("00010f107f80ff", Vault.hex(b))
        assertArrayEquals(b, Vault.unhex(Vault.hex(b)))
    }

    @Test fun headlessWrapUnwrapHex() {
        val h = Headless.wrap("00112233")!!
        assertEquals("00112233", Headless.unwrap(h))
        assertNull(Headless.unwrap("zz"))
        assertNull(Headless.unwrap("00"))
    }

    @Test fun signAliasAlternatesAndSurvives() {
        assertEquals(Vault.SIGN_ALIAS, Vault.signAlias(app))
        assertEquals(Vault.SIGN_ALIAS_ALT, Vault.spareSignAlias(app))
        assertTrue(Vault.setSignAlias(app, Vault.SIGN_ALIAS_ALT))
        assertEquals(Vault.SIGN_ALIAS_ALT, Vault.signAlias(app))
        assertEquals(Vault.SIGN_ALIAS, Vault.spareSignAlias(app))
        // bilinmeyen değer varsayılana düşer
        Vault.prefs(app).edit().putString("sign_alias", "başka").commit()
        assertEquals(Vault.SIGN_ALIAS, Vault.signAlias(app))
        assertNotEquals(Vault.signAlias(app), Vault.spareSignAlias(app))
    }

    @Test fun coreDirEmptyMeansNull() {
        assertNull(Vault.coreDir(app))
        Vault.prefs(app).edit().putString("core_dir", "").commit()
        assertNull(Vault.coreDir(app))
        Vault.prefs(app).edit().putString("core_dir", "/x").commit()
        assertEquals("/x", Vault.coreDir(app))
    }
}
