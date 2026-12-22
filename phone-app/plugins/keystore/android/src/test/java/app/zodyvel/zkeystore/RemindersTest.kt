package app.zodyvel.zkeystore

import android.Manifest
import android.app.AlarmManager
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.After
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
import java.io.File
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class RemindersTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val am: AlarmManager get() = app.getSystemService(Context.ALARM_SERVICE) as AlarmManager
    private val nm: NotificationManager get() = app.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    @Before fun setUp() {
        FakeAndroidKeyStore.install()
        org.robolectric.shadows.ShadowAlarmManager.setCanScheduleExactAlarms(true)
    }

    @After fun tearDown() = FakeAndroidKeyStore.uninstall()

    private fun at(minutesAhead: Long): LocalDateTime = LocalDateTime.now().plusMinutes(minutesAhead).withSecond(0).withNano(0)
    private fun ms(t: LocalDateTime) = t.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()

    private fun item(key: Int, t: LocalDateTime, lead: Int = 0, title: String = "Başlık$key") =
        """{"key":$key,"date":"${t.format(DateTimeFormatter.ISO_LOCAL_DATE)}","time":"${t.format(DateTimeFormatter.ofPattern("HH:mm"))}","lead":$lead,"title":"$title"}"""

    private fun list(vararg items: String) = "[" + items.joinToString(",") + "]"

    private fun alarms() = shadowOf(am).scheduledAlarms
    private fun keys() = alarms().map { it.operation!!.let { op -> shadowOf(op).savedIntent.getIntExtra("key", -1) } }.sorted()
    private fun file() = File(app.filesDir, "reminders.bin")

    @Test fun syncSchedulesFutureAlarmsOnly() {
        val soon = at(120)
        Reminders.sync(app, list(item(1, soon), item(2, at(-60)), item(3, at(240))))
        assertEquals(listOf(1, 3), keys())
        assertEquals(ms(soon), alarms().first { shadowOf(it.operation).savedIntent.getIntExtra("key", -1) == 1 }.triggerAtMs)
    }

    @Test fun leadTimeShiftsTrigger() {
        val t = at(300)
        Reminders.sync(app, list(item(7, t, lead = 30)))
        assertEquals(ms(t) - 30 * 60_000L, alarms().single().triggerAtMs)
    }

    @Test fun alarmScheduledWithAndWithoutExactPermission() {
        Reminders.sync(app, list(item(1, at(120))))
        assertTrue(alarms().single().isAllowWhileIdle)
        // izin yokken yedek yol: yine kurulur (kesin değil)
        org.robolectric.shadows.ShadowAlarmManager.setCanScheduleExactAlarms(false)
        Reminders.sync(app, list(item(1, at(120))))
        assertEquals(1, alarms().size)
        assertTrue(alarms().single().isAllowWhileIdle)
    }

    @Test fun alarmIntentCarriesOnlyKeyNotTitle() {
        Reminders.sync(app, list(item(5, at(90), title = "GIZLI-TOPLANTI")))
        val i = shadowOf(alarms().single().operation).savedIntent
        assertEquals(ReminderReceiver::class.java.name, i.component!!.className)
        assertEquals(setOf("key"), i.extras!!.keySet())
        assertFalse(i.toString().contains("GIZLI"))
    }

    @Test fun resyncReplacesAndRemovesDeletedPlans() {
        Reminders.sync(app, list(item(1, at(60)), item(2, at(120)), item(3, at(180))))
        assertEquals(listOf(1, 2, 3), keys())
        Reminders.sync(app, list(item(2, at(120))))
        assertEquals("silinen planların alarmı kalkmalı", listOf(2), keys())
        assertNull(Reminders.find(app, 1))
        assertNotNull(Reminders.find(app, 2))
    }

    @Test fun emptySyncCancelsEverythingAndDeletesFile() {
        Reminders.sync(app, list(item(1, at(60))))
        assertTrue(file().exists())
        Reminders.sync(app, "[]")
        assertEquals(0, alarms().size)
        assertFalse(file().exists())
        assertNull(Reminders.find(app, 1))
    }

    @Test fun malformedJsonKeepsOldAlarmsAndFile() {
        Reminders.sync(app, list(item(1, at(60))))
        val before = file().readBytes()
        try {
            Reminders.sync(app, "{bozuk")
        } catch (e: Exception) {
        }
        assertEquals(listOf(1), keys())
        assertTrue(before.contentEquals(file().readBytes()))
    }

    @Test fun fileIsEncryptedAtRest() {
        Reminders.sync(app, list(item(1, at(60), title = "GIZLI-TOPLANTI")))
        val raw = file().readBytes()
        assertFalse(String(raw, Charsets.ISO_8859_1).contains("GIZLI-TOPLANTI"))
        assertFalse(String(raw, Charsets.ISO_8859_1).contains("\"key\""))
        assertEquals("GIZLI-TOPLANTI", Reminders.find(app, 1)!!.title)
    }

    @Test fun rearmRebuildsAlarmsFromEncryptedFile() {
        Reminders.sync(app, list(item(1, at(60)), item(2, at(120))))
        for (a in alarms().toList()) am.cancel(a.operation!!)
        assertEquals(0, alarms().size)
        Reminders.rearm(app)
        assertEquals(listOf(1, 2), keys())
    }

    @Test fun rearmWithoutFileOrWithCorruptFileDoesNothing() {
        Reminders.rearm(app)
        assertEquals(0, alarms().size)
        file().writeBytes(ByteArray(40) { 9 })
        Reminders.rearm(app)
        assertEquals(0, alarms().size)
    }

    // ---- bildirim ----

    private fun fire(key: Int) {
        ReminderReceiver().onReceive(app, Intent(app, ReminderReceiver::class.java).putExtra("key", key))
    }

    private fun grantNotif() = shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)

    @Test fun receiverShowsPrivateNotificationWithContentFreePublicVersion() {
        grantNotif()
        Reminders.sync(app, list(item(4, at(60), lead = 10, title = "Doktor")))
        fire(4)
        val n = shadowOf(nm).getNotification("zv_agenda", 4)
        assertNotNull(n)
        assertEquals("Doktor", n.extras.getCharSequence(Notification.EXTRA_TITLE).toString())
        assertEquals(Notification.VISIBILITY_PRIVATE, n.visibility)
        assertEquals(Notification.VISIBILITY_PUBLIC, n.publicVersion.visibility)
        assertEquals("1 hatırlatma", n.publicVersion.extras.getCharSequence(Notification.EXTRA_TEXT).toString())
        assertFalse(n.publicVersion.extras.keySet().any { n.publicVersion.extras.get(it)?.toString()?.contains("Doktor") == true })
    }

    @Test fun receiverIgnoresUnknownKeyAndMissingKey() {
        grantNotif()
        Reminders.sync(app, list(item(4, at(60))))
        fire(999)
        ReminderReceiver().onReceive(app, Intent(app, ReminderReceiver::class.java))
        assertEquals(0, shadowOf(nm).size())
    }

    @Test fun noNotificationWithoutPostNotificationsPermission() {
        shadowOf(app).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        Reminders.sync(app, list(item(4, at(60))))
        fire(4)
        assertEquals(0, shadowOf(nm).size())
    }
}
