package app.zodyvel.zkeystore

import android.app.Application
import android.content.ClipData
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import androidx.test.core.app.ApplicationProvider
import org.json.JSONArray
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File

/** Başka bir uygulamanın belge sağlayıcısını taklit eder: ad/boyut sorgusu + dosya tanıtıcısı. */
class DocsProvider : ContentProvider() {
    companion object {
        val files = HashMap<String, Pair<String, File>>() // yol parçası -> (görünen ad, dosya)
    }

    override fun onCreate() = true

    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? {
        val (name, f) = files[uri.lastPathSegment] ?: return null
        return MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)).apply { addRow(arrayOf(name, f.length())) }
    }

    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, v: ContentValues?): Uri? = null
    override fun delete(uri: Uri, s: String?, a: Array<out String>?) = 0
    override fun update(uri: Uri, v: ContentValues?, s: String?, a: Array<out String>?) = 0

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val (_, f) = files[uri.lastPathSegment] ?: throw java.io.FileNotFoundException()
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class TransfersTest {
    @get:Rule val tmp = TemporaryFolder()
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private lateinit var core: File

    @Before fun setUp() {
        Robolectric.setupContentProvider(DocsProvider::class.java, "com.example.docs")
        core = tmp.newFolder("core")
        Vault.prefs(app).edit().putString("core_dir", core.absolutePath).commit()
    }

    @After fun tearDown() {
        DocsProvider.files.clear()
    }

    private fun doc(id: String, name: String, bytes: ByteArray): Uri {
        val f = tmp.newFile("$id.src")
        f.writeBytes(bytes)
        DocsProvider.files[id] = name to f
        return Uri.parse("content://com.example.docs/doc/$id")
    }

    private fun random(n: Int) = ByteArray(n).also { java.util.Random(42).nextBytes(it) }

    @Test fun stageCopiesOriginalBytesExactlyAndKeepsDisplayName() {
        // JPEG benzeri baytlar (EXIF dahil olabilir): hiçbir şey değişmemeli.
        val head = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte(), 0xE1.toByte(), 0x00, 0x10, 0x45, 0x78, 0x69, 0x66)
        val jpeg = head + random(300_000)
        val u = doc("1", "IMG_4021.jpg", jpeg)
        val res = Transfers.stage(app, listOf(u))
        val files = res.getJSONArray("files")
        assertEquals(1, files.length())
        val o = files.getJSONObject(0)
        assertEquals("IMG_4021.jpg", o.getString("name"))
        assertEquals(jpeg.size.toLong(), o.getLong("size"))
        val dest = File(o.getString("path"))
        assertEquals(File(core, "outbox"), dest.parentFile)
        assertTrue(dest.name.endsWith(".bin") && !dest.name.contains("IMG"))
        assertArrayEquals(jpeg, dest.readBytes())
        assertEquals(0, res.getJSONArray("rejected").length())
    }

    @Test fun stageRejectsOversizeAndLeavesNoFile() {
        val u = doc("2", "buyuk.bin", random(5000))
        val res = Transfers.stage(app, listOf(u), max = 1000)
        assertEquals(0, res.getJSONArray("files").length())
        assertEquals("size", res.getJSONArray("rejected").getJSONObject(0).getString("why"))
        assertEquals(emptyList<String>(), File(core, "outbox").list()!!.toList())
    }

    @Test fun onlyContentSchemeAndNotOwnProviderAreAcceptable() {
        assertTrue(Transfers.acceptable(app, Uri.parse("content://com.android.providers.media.documents/document/image%3A1")))
        assertFalse(Transfers.acceptable(app, Uri.parse("file:///data/data/app.zodyvel.phone/files/pair.json")))
        assertFalse(Transfers.acceptable(app, Uri.parse("content://${app.packageName}.fileprovider/x")))
        assertFalse(Transfers.acceptable(app, Uri.parse("https://example.com/a.png")))
        val rej = Transfers.stage(app, listOf(Uri.parse("file:///data/data/app.zodyvel.phone/files/pair.json"))).getJSONArray("rejected")
        assertEquals("source", rej.getJSONObject(0).getString("why"))
    }

    @Test fun singleShareIntentIsConsumedAndFiltered() {
        val u = doc("3", "belge.pdf", random(100))
        val i = Intent(Intent.ACTION_SEND).setType("application/pdf").putExtra(Intent.EXTRA_STREAM, u)
        assertTrue(Transfers.isShare(i))
        val rejected = JSONArray()
        val uris = Transfers.takeShare(app, i, rejected)
        assertEquals(listOf(u), uris)
        // Yeniden teslim (ekran döndürme) aynı dosyayı bir daha eklemesin.
        assertNull(i.action)
        assertFalse(i.hasExtra(Intent.EXTRA_STREAM))
        assertEquals(emptyList<Uri>(), Transfers.takeShare(app, i, rejected))
        assertEquals(0, rejected.length())
    }

    @Test fun multipleShareHandlesImagesAndDocumentsAndDropsBadSources() {
        val a = doc("4", "a.png", random(10))
        val b = doc("5", "b.pdf", random(10))
        val evil = Uri.parse("file:///data/data/app.zodyvel.phone/files/pair.json")
        val i = Intent(Intent.ACTION_SEND_MULTIPLE).setType("*/*").putParcelableArrayListExtra(Intent.EXTRA_STREAM, arrayListOf(a, b, evil))
        val rejected = JSONArray()
        val uris = Transfers.takeShare(app, i, rejected)
        assertEquals(listOf(a, b), uris)
        assertEquals(1, rejected.length())
        val res = Transfers.stage(app, uris, rejected = rejected)
        assertEquals(2, res.getJSONArray("files").length())
        assertEquals(listOf("a.png", "b.pdf"), (0 until 2).map { res.getJSONArray("files").getJSONObject(it).getString("name") })
    }

    @Test fun clipDataUrisAreCollectedWithoutDuplicates() {
        val a = doc("6", "x.jpg", random(10))
        val i = Intent(Intent.ACTION_SEND).setType("image/jpeg").putExtra(Intent.EXTRA_STREAM, a)
        i.clipData = ClipData.newRawUri("", a)
        assertEquals(listOf(a), Transfers.urisOf(i))
    }

    @Test fun nonShareIntentsAreIgnored() {
        val i = Intent(Intent.ACTION_VIEW)
        assertFalse(Transfers.isShare(i))
        assertFalse(Transfers.isShare(null))
        assertEquals(emptyList<Uri>(), Transfers.takeShare(app, i, JSONArray()))
    }

    @Test fun copyLimitedStopsAtLimit() {
        val out = ByteArrayOutputStream()
        assertTrue(Transfers.copyLimited(ByteArrayInputStream(random(1000)), out, 1000))
        assertEquals(1000, out.size())
        assertFalse(Transfers.copyLimited(ByteArrayInputStream(random(1001)), ByteArrayOutputStream(), 1000))
    }

    @Test fun saveTargetsGalleryForImagesAndDownloadsForDocuments() {
        assertEquals("Galeri", Transfers.target("foto.JPG").label)
        assertEquals("Galeri", Transfers.target("ekran.png").label)
        assertEquals("İndirilenler", Transfers.target("fatura.pdf").label)
        assertEquals("İndirilenler", Transfers.target("arsiv.zip").label)
        assertTrue(Transfers.target("a.pdf").relative.endsWith("/Zodyvel"))
        assertEquals("image/jpeg", Transfers.mimeOf("a.jpg"))
        assertEquals("application/octet-stream", Transfers.mimeOf("noext"))
    }
}
