package app.zodyvel.zkeystore

import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class NotifierTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val nm: NotificationManager get() = app.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    @Before fun setUp() {
        Notifier.clearAll(app)
        Notifier.activityClass = null
        Notifier.ensureChannels(app)
    }

    private fun title(n: Notification) = n.extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()
    private fun text(n: Notification) = n.extras.getCharSequence(Notification.EXTRA_TEXT)?.toString()
    private fun approval(id: String) = shadowOf(nm).getNotification(id, 1)

    /** Bildirimin (gizli ve genel sürümü) tüm metin alanları tek dizgede. */
    private fun allText(n: Notification): String {
        val sb = StringBuilder()
        for (k in n.extras.keySet()) sb.append(n.extras.get(k)?.toString() ?: "").append('|')
        n.publicVersion?.let { p -> for (k in p.extras.keySet()) sb.append(p.extras.get(k)?.toString() ?: "").append('|') }
        n.actions?.forEach { sb.append(it.title).append('|') }
        return sb.toString()
    }

    @Test fun channelsAreCreatedWithPrivateLockscreenVisibility() {
        for (id in listOf(Notifier.CH_SERVICE, Notifier.CH_ALERT, Notifier.CH_INFO)) {
            val ch = nm.getNotificationChannel(id)
            assertNotNull(id, ch)
            assertEquals(id, Notification.VISIBILITY_PRIVATE, ch.lockscreenVisibility)
        }
        assertEquals(NotificationManager.IMPORTANCE_HIGH, nm.getNotificationChannel(Notifier.CH_ALERT).importance)
    }

    @Test fun approvalIsPrivateWithContentFreePublicVersion() {
        Notifier.post(app, "approval", "ap1", "Oturum A", "rm -rf / SIR-ISTEM-METNI", true)
        val n = approval("ap1")
        assertNotNull(n)
        assertEquals(Notification.VISIBILITY_PRIVATE, n.visibility)
        assertEquals("Onay bekliyor", title(n))
        assertEquals("Oturum A", text(n))

        val pub = n.publicVersion
        assertNotNull("publicVersion şart", pub)
        assertEquals(Notification.VISIBILITY_PUBLIC, pub.visibility)
        assertEquals("Zodyvel", title(pub))
        assertEquals("1 onay bekliyor", text(pub))
        assertFalse("kilit ekranı sürümünde oturum adı olmamalı", allText(pub).contains("Oturum A"))
    }

    @Test fun commandOrPromptTextNeverEntersNotification() {
        Notifier.post(app, "approval", "ap2", "Oturum B", "rm -rf / SIR-ISTEM-METNI", true)
        val n = approval("ap2")
        assertFalse(allText(n).contains("SIR-ISTEM-METNI"))
        assertFalse(allText(n).contains("rm -rf"))
    }

    @Test fun publicCountFollowsPendingApprovals() {
        Notifier.approval(app, "a", "S1", true)
        Notifier.approval(app, "b", "S2", true)
        assertEquals("2 onay bekliyor", text(approval("b").publicVersion))
        Notifier.cancelApproval(app, "a")
        assertNull(approval("a"))
        Notifier.approval(app, "c", "S3", true)
        assertEquals("2 onay bekliyor", text(approval("c").publicVersion))
        Notifier.cancelApproval(app, "b")
        Notifier.cancelApproval(app, "c")
        Notifier.approval(app, "d", "S4", true)
        assertEquals("1 onay bekliyor", text(approval("d").publicVersion))
    }

    @Test fun approvalActionsRequireAuthAndCarryNonce() {
        Notifier.approval(app, "ap3", "S", true)
        val acts = approval("ap3").actions
        assertEquals(2, acts.size)
        assertEquals("İzin ver", acts[0].title.toString())
        assertEquals("Reddet", acts[1].title.toString())
        for (a in acts) assertTrue("kilit açıkken çalışmalı", a.isAuthenticationRequired)

        val allow = shadowOf(acts[0].actionIntent).savedIntent
        val deny = shadowOf(acts[1].actionIntent).savedIntent
        assertEquals(Notifier.ACTION_DECIDE, allow.action)
        assertEquals(Notifier.nonce, allow.getStringExtra(Notifier.X_NONCE))
        assertEquals("ap3", allow.getStringExtra(Notifier.X_ID))
        assertTrue(allow.getBooleanExtra(Notifier.X_ALLOW, false))
        assertFalse(deny.getBooleanExtra(Notifier.X_ALLOW, true))
        // Her düğme ayrı veri URI'si taşır (A-D1)
        assertTrue(allow.data != deny.data)
    }

    @Test fun approvalWithoutPermissionHasNoActions() {
        Notifier.approval(app, "ap4", "S", false)
        val n = approval("ap4")
        assertTrue(n.actions == null || n.actions.isEmpty())
    }

    @Test fun finishedAndInfoAreContentFree() {
        Notifier.post(app, "finished", "", "Oturum C", "", false)
        Notifier.post(app, "failed", "", "Oturum D", "", false)
        Notifier.post(app, "info", "", "", "Merhaba GIZLI", false)
        val all = shadowOf(nm).allNotifications
        assertEquals(3, all.size)
        for (n in all) {
            assertEquals(Notification.VISIBILITY_PRIVATE, n.visibility)
            assertNotNull(n.publicVersion)
            assertEquals(Notification.VISIBILITY_PUBLIC, n.publicVersion.visibility)
            assertFalse(allText(n.publicVersion).contains("Oturum"))
            assertFalse(allText(n.publicVersion).contains("GIZLI"))
        }
        val pubs = all.map { text(it.publicVersion) }.toSet()
        assertEquals(setOf("Bir görev bitti", "Bir görev hata verdi", "Zodyvel: yeni bildirim"), pubs)
    }

    @Test fun serviceNotificationIsOngoingAndPrivate() {
        val n = Notifier.serviceNotification(app, "Bağlı · 2 onay bekliyor")
        assertTrue(n.flags and Notification.FLAG_ONGOING_EVENT != 0)
        assertEquals(Notification.VISIBILITY_PRIVATE, n.visibility)
        assertEquals("Çalışıyor", text(n.publicVersion))
        assertFalse(allText(n.publicVersion).contains("onay"))
    }

    @Test fun updateServiceSkipsUnchangedText() {
        Notifier.updateService(app, "Bağlı")
        assertEquals(1, shadowOf(nm).size())
        nm.cancelAll()
        Notifier.updateService(app, "Bağlı") // aynı metin: yeniden yayınlanmaz
        assertEquals(0, shadowOf(nm).size())
        Notifier.updateService(app, "Kopuk")
        assertEquals(1, shadowOf(nm).size())
    }

    @Test fun goneAndClearAllRemoveApprovals() {
        Notifier.post(app, "approval", "x", "S", "", true)
        Notifier.post(app, "gone", "x", "", "", false)
        assertNull(approval("x"))
        Notifier.post(app, "approval", "y", "S", "", true)
        Notifier.clearAll(app)
        assertEquals(0, shadowOf(nm).size())
    }

    @Test fun staleApprovalsAreClearedButCurrentOnesStay() {
        // önceki süreçten kalan: bu süreçte yayınlanmamış etiket
        val stale = Notification.Builder(app, Notifier.CH_ALERT).setSmallIcon(R.drawable.ic_zv_notif).setContentTitle("eski").build()
        nm.notify("eski-id", 1, stale)
        Notifier.approval(app, "yeni-id", "S", true)
        val f = Notifier::class.java.getDeclaredField("staleCleared").apply { isAccessible = true }
        f.setBoolean(Notifier, false)
        Notifier.clearStaleApprovals(app)
        assertNull(approval("eski-id"))
        assertNotNull(approval("yeni-id"))
    }

    // ---- bildirim eylemi intent jetonu ----

    private fun decide(nonce: String?, id: String?, allow: Boolean, action: String? = Notifier.ACTION_DECIDE): Intent {
        val i = Intent().setAction(action)
        if (nonce != null) i.putExtra(Notifier.X_NONCE, nonce)
        if (id != null) i.putExtra(Notifier.X_ID, id)
        i.putExtra(Notifier.X_ALLOW, allow)
        return i
    }

    @Test fun nonceIsRandomHexAndStablePerProcess() {
        assertTrue(Regex("[0-9a-f]{32}").matches(Notifier.nonce))
        assertEquals(Notifier.nonce, Notifier.nonce)
    }

    @Test fun validIntentIsAccepted() {
        val d = Notifier.parseDecision(decide(Notifier.nonce, "id1", true))
        assertNotNull(d)
        assertEquals("id1", d!!.id)
        assertTrue(d.allow)
        assertFalse(Notifier.parseDecision(decide(Notifier.nonce, "id1", false))!!.allow)
    }

    @Test fun forgedOrMalformedIntentsAreRejected() {
        assertNull(Notifier.parseDecision(null))
        assertNull("jeton yok", Notifier.parseDecision(decide(null, "id1", true)))
        assertNull("yanlış jeton", Notifier.parseDecision(decide("0".repeat(32), "id1", true)))
        assertNull("boş jeton", Notifier.parseDecision(decide("", "id1", true)))
        assertNull("kimlik yok", Notifier.parseDecision(decide(Notifier.nonce, null, true)))
        assertNull("boş kimlik", Notifier.parseDecision(decide(Notifier.nonce, "", true)))
        assertNull("yanlış eylem", Notifier.parseDecision(decide(Notifier.nonce, "id1", true, "android.intent.action.VIEW")))
        assertNull("eylemsiz", Notifier.parseDecision(decide(Notifier.nonce, "id1", true, null)))
    }

    @Test fun intentFromPendingIntentRoundTripsThroughParse() {
        Notifier.approval(app, "rt", "S", true)
        val acts = approval("rt").actions
        val allow = Notifier.parseDecision(shadowOf(acts[0].actionIntent).savedIntent)
        val deny = Notifier.parseDecision(shadowOf(acts[1].actionIntent).savedIntent)
        assertEquals("rt", allow!!.id); assertTrue(allow.allow)
        assertEquals("rt", deny!!.id); assertFalse(deny.allow)
    }

    // ---- G8b: gelen dosya bildirimi içeriksiz ----

    @Test fun receivedFileNotificationHasNoFileNameAnywhere() {
        Notifier.post(app, "received", "", "belge-GIZLI.pdf", "belge-GIZLI.pdf", false)
        val all = shadowOf(nm).allNotifications
        assertEquals(1, all.size)
        val n = all[0]
        assertEquals(Notification.VISIBILITY_PRIVATE, n.visibility)
        assertEquals(Notification.VISIBILITY_PUBLIC, n.publicVersion.visibility)
        assertEquals("Zodyvel: 1 dosya geldi", text(n.publicVersion))
        assertFalse(allText(n).contains("GIZLI"))
        assertFalse(allText(n).contains(".pdf"))
        assertEquals(Notifier.CH_INFO, n.channelId)
    }
}
