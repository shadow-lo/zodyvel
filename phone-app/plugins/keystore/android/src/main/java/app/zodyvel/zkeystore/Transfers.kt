package app.zodyvel.zkeystore

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.security.SecureRandom

/**
 * G8b · Dosya aktarımı (Android tarafı). Rust çekirdeği (`zodyvel-phone-core::xfer`) protokolü ve cihaz kilidi kuralını
 * yürütür; burası yalnız dosyaları ÖZGÜN baytlarıyla uygulamanın özel klasörüne taşır:
 *  - Galeri/belge seçici ve paylaşım menüsü ("Zodyvel'e gönder") URI'lerini ContentResolver akışıyla `outbox`a kopyalar
 *    (yeniden sıkıştırma, küçültme, EXIF silme YOK: bayt bayt kopya).
 *  - Yalnız `content://` kabul edilir; `file://` ve uygulamanın kendi sağlayıcısı reddedilir (kendi özel dosyalarımız
 *    paylaşım yoluyla dışarı sızdırılamaz).
 *  - Gelen dosya yalnız kullanıcı dokununca Galeri/İndirilenler'e kopyalanır.
 * Dosya adı ve içeriği günlüğe/bildirime yazılmaz.
 */
object Transfers {
    /** Tek dosyanın en büyük boyutu (Rust `XFER_MAX` ile aynı: 200 MB). */
    const val MAX_BYTES = 200L * 1024 * 1024

    /** Kopyalanan geçici dosyaların klasörü; Rust yalnız bunun DOĞRUDAN çocuklarını kabul eder. */
    fun outDir(ctx: Context): File {
        val base = Vault.coreDir(ctx)?.let { File(it) } ?: ctx.filesDir
        return File(base, "outbox")
    }

    fun isShare(intent: Intent?): Boolean =
        intent != null && (intent.action == Intent.ACTION_SEND || intent.action == Intent.ACTION_SEND_MULTIPLE)

    /** Paylaşılan URI'ler (yalnız bu uygulamanın kabul ettikleri değil; süzme `acceptable`'da). */
    @Suppress("DEPRECATION")
    fun urisOf(intent: Intent): List<Uri> {
        val out = LinkedHashSet<Uri>()
        intent.clipData?.let { c -> for (i in 0 until c.itemCount) c.getItemAt(i).uri?.let { out.add(it) } }
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val u = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                if (u != null) out.add(u)
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val l = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java) else intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                l?.forEach { out.add(it) }
            }
        }
        return out.toList()
    }

    /** Yalnız `content://` ve uygulamanın kendi sağlayıcısı dışındakiler. */
    fun acceptable(ctx: Context, u: Uri): Boolean =
        u.scheme == "content" && u.authority != null && u.authority != "${ctx.packageName}.fileprovider" && !(u.authority ?: "").startsWith(ctx.packageName)

    /**
     * Paylaşım niyetini tüketir (ekran döndürmede yeniden işlenmesin) ve kabul edilebilir URI'leri döndürür.
     * Reddedilenlerin sayısı `rejected`e eklenir.
     */
    fun takeShare(ctx: Context, intent: Intent?, rejected: JSONArray): List<Uri> {
        if (!isShare(intent)) return emptyList()
        val all = urisOf(intent!!)
        intent.action = null
        intent.removeExtra(Intent.EXTRA_STREAM)
        intent.clipData = null
        val ok = ArrayList<Uri>()
        for (u in all) {
            if (acceptable(ctx, u)) ok.add(u) else rejected.put(JSONObject().put("name", "dosya").put("why", "source"))
        }
        return ok
    }

    private fun hex(): String {
        val b = ByteArray(12)
        SecureRandom().nextBytes(b)
        return b.joinToString("") { "%02x".format(it) }
    }

    /** Görünen ad (yoksa son yol parçası); yol ayırıcılar Rust'ta temizlenir. */
    fun displayName(ctx: Context, u: Uri): String {
        try {
            ctx.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (i >= 0 && !c.isNull(i)) return c.getString(i)
                }
            }
        } catch (e: Exception) {
        }
        return u.lastPathSegment ?: "dosya"
    }

    /** Akışı bayt bayt kopyalar; `max`'ı aşarsa `false` (çağıran dosyayı siler). Bellekte yalnız 64 KB tutulur. */
    fun copyLimited(input: InputStream, out: OutputStream, max: Long): Boolean {
        val buf = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val n = input.read(buf)
            if (n < 0) return true
            total += n
            if (total > max) return false
            out.write(buf, 0, n)
        }
    }

    /**
     * URI'leri `outbox`a kopyalar. Dönen: `{"files":[{path,name,size}],"rejected":[{name,why}]}`. Ağır iş: ana iş
     * parçacığında çağırma. `max`: sınama için küçültülebilir.
     */
    fun stage(ctx: Context, uris: List<Uri>, max: Long = MAX_BYTES, rejected: JSONArray = JSONArray()): JSONObject {
        val files = JSONArray()
        val dir = outDir(ctx).apply { mkdirs() }
        for (u in uris) {
            val name = displayName(ctx, u)
            if (!acceptable(ctx, u)) {
                rejected.put(JSONObject().put("name", name).put("why", "source"))
                continue
            }
            val dest = File(dir, hex() + ".bin")
            try {
                val ok = ctx.contentResolver.openInputStream(u)?.use { input -> dest.outputStream().use { o -> copyLimited(input, o, max) } }
                if (ok == null) {
                    dest.delete()
                    rejected.put(JSONObject().put("name", name).put("why", "read"))
                } else if (!ok) {
                    dest.delete()
                    rejected.put(JSONObject().put("name", name).put("why", "size"))
                } else {
                    files.put(JSONObject().put("path", dest.absolutePath).put("name", name).put("size", dest.length()))
                }
            } catch (e: Exception) {
                dest.delete()
                rejected.put(JSONObject().put("name", name).put("why", "read"))
            }
        }
        return JSONObject().put("files", files).put("rejected", rejected)
    }

    // ---- Kaydet (yalnız kullanıcı dokununca) ----

    class Target(val resolverUri: Uri, val relative: String, val label: String)

    /** Görseller Galeri'ye (Pictures/Zodyvel), diğerleri İndirilenler'e (Download/Zodyvel). */
    fun target(name: String): Target {
        val mime = mimeOf(name)
        return if (mime.startsWith("image/")) {
            Target(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, Environment.DIRECTORY_PICTURES + "/Zodyvel", "Galeri")
        } else {
            Target(MediaStore.Downloads.EXTERNAL_CONTENT_URI, Environment.DIRECTORY_DOWNLOADS + "/Zodyvel", "İndirilenler")
        }
    }

    fun mimeOf(name: String): String {
        val ext = name.substringAfterLast('.', "").lowercase()
        // Sistem tablosu eksik olabilir (özellikle HEIC/WEBP): yaygın görseller için yedek tablo, görsel Galeri'ye gitsin.
        val known = mapOf(
            "jpg" to "image/jpeg", "jpeg" to "image/jpeg", "png" to "image/png", "gif" to "image/gif", "webp" to "image/webp",
            "heic" to "image/heic", "heif" to "image/heif", "bmp" to "image/bmp", "pdf" to "application/pdf",
        )
        return known[ext] ?: MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
    }

    /** Dosyayı Galeri/İndirilenler'e kopyalar; dönen: "Galeri" | "İndirilenler". Özgün dosya gelen kutusunda kalır. */
    fun save(ctx: Context, src: File, name: String): String {
        val t = target(name)
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(name))
            put(MediaStore.MediaColumns.RELATIVE_PATH, t.relative)
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val cr = ctx.contentResolver
        val uri = cr.insert(t.resolverUri, values) ?: throw IllegalStateException("insert")
        try {
            cr.openOutputStream(uri)!!.use { o -> src.inputStream().use { it.copyTo(o) } }
            cr.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            cr.delete(uri, null, null)
            throw e
        }
        return t.label
    }
}
