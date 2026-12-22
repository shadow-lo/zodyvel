package app.zodyvel.zkeystore

import android.app.AlarmManager
import android.app.Application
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
import org.junit.rules.TemporaryFolder
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.time.LocalDateTime

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class BootReceiverTest {
    @get:Rule val tmp = TemporaryFolder()
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val am: AlarmManager get() = app.getSystemService(Context.ALARM_SERVICE) as AlarmManager
    private lateinit var core: File

    @Before fun setUp() {
        FakeAndroidKeyStore.install()
        org.robolectric.shadows.ShadowAlarmManager.setCanScheduleExactAlarms(true)
        core = tmp.newFolder("core")
        Vault.prefs(app).edit().putString("core_dir", core.absolutePath).commit()
        val t = LocalDateTime.now().plusHours(2).withSecond(0).withNano(0)
        Reminders.sync(app, """[{"key":1,"date":"${t.toLocalDate()}","time":"${"%02d:%02d".format(t.hour, t.minute)}","lead":0,"title":"x"}]""")
        clearAlarms()
        while (shadowOf(app).nextStartedService != null) {
        }
    }

    @After fun tearDown() = FakeAndroidKeyStore.uninstall()

    private fun clearAlarms() {
        for (a in shadowOf(am).scheduledAlarms.toList()) am.cancel(a.operation!!)
    }

    private fun send(action: String?) = BootReceiver().onReceive(app, Intent(action))
    private fun enableBoot(pair: Boolean = true, off: Boolean = false) {
        File(core, "boot.on").writeText("1")
        if (pair) File(core, "pair.json").writeText("{}")
        if (off) File(core, "live.off").writeText("1")
    }

    @Test fun rearmingActionsRebuildAlarms() {
        for (a in listOf(
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED, Intent.ACTION_TIMEZONE_CHANGED,
            Intent.ACTION_TIME_CHANGED, AlarmManager.ACTION_SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED,
        )) {
            clearAlarms()
            send(a)
            assertEquals(a, 1, shadowOf(am).scheduledAlarms.size)
        }
    }

    @Test fun unexpectedOrMissingActionDoesNothing() {
        enableBoot()
        send("android.intent.action.VIEW")
        send("app.evil.BOOT_COMPLETED")
        send(null)
        assertEquals(0, shadowOf(am).scheduledAlarms.size)
        assertNull(shadowOf(app).nextStartedService)
    }

    @Test fun bootStartsHeadlessServiceWhenEnabledAndPaired() {
        enableBoot()
        send(Intent.ACTION_BOOT_COMPLETED)
        val s = shadowOf(app).nextStartedService
        assertNotNull(s)
        assertEquals(BridgeService::class.java.name, s.component!!.className)
        assertTrue(s.getBooleanExtra("headless", false))
    }

    @Test fun packageReplacedAlsoStartsService() {
        enableBoot()
        send(Intent.ACTION_MY_PACKAGE_REPLACED)
        assertNotNull(shadowOf(app).nextStartedService)
    }

    @Test fun noServiceWithoutOptInPairingOrWhenStopped() {
        send(Intent.ACTION_BOOT_COMPLETED) // boot.on yok
        assertNull(shadowOf(app).nextStartedService)
        enableBoot(pair = false)
        send(Intent.ACTION_BOOT_COMPLETED) // eşleşme yok
        assertNull(shadowOf(app).nextStartedService)
        File(core, "pair.json").writeText("{}")
        File(core, "live.off").writeText("1") // kullanıcı durdurdu
        send(Intent.ACTION_BOOT_COMPLETED)
        assertNull(shadowOf(app).nextStartedService)
    }

    @Test fun timeChangeNeverStartsService() {
        enableBoot()
        send(Intent.ACTION_TIME_CHANGED)
        send(Intent.ACTION_TIMEZONE_CHANGED)
        assertNull(shadowOf(app).nextStartedService)
        assertFalse(shadowOf(am).scheduledAlarms.isEmpty())
    }

    @Test fun noCoreDirMeansNoService() {
        Vault.prefs(app).edit().remove("core_dir").commit()
        enableBoot()
        send(Intent.ACTION_BOOT_COMPLETED)
        assertNull(shadowOf(app).nextStartedService)
    }

    @Test fun corruptReminderFileDoesNotBlockServiceStart() {
        File(app.filesDir, "reminders.bin").writeBytes(ByteArray(30) { 3 })
        enableBoot()
        send(Intent.ACTION_BOOT_COMPLETED)
        assertNotNull(shadowOf(app).nextStartedService)
    }
}
