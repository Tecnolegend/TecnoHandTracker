package com.tecnolegend.tecnohandtracker

import android.app.ActivityManager
import android.content.Intent
import android.graphics.Rect
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Milestone 1 acceptance. The screens run in ":ui" while this test runs in the main process, so
 * everything goes through the accessibility tree. Finding a control also proves TalkBack can.
 */
@RunWith(AndroidJUnit4::class)
class LifecycleTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
    private val packageName = context.packageName

    @Before
    fun launch() {
        device.wakeUp()
        device.pressHome()
        open()
        waitFor("Tracking core")
    }

    @After
    fun reset() {
        device.setOrientationNatural()
        device.unfreezeRotation()
        closeTasks()
    }

    @Test
    fun rustScreenTalksToTrackingProcess() {
        val status = waitFor("Tracking core").text
        assertEquals("Tracking core ${NativeCore.version()} connected", status)
        assertNotEquals(uiPid(), android.os.Process.myPid())
        screenshot("home")
    }

    @Test
    fun tapReachesButton() {
        waitFor("Test tap").click()
        waitFor("Taps: 1")
    }

    @Test
    fun contentStaysOutOfSystemBars() {
        assertInsideBars(waitFor("TecnoHandTracker").visibleBounds)
    }

    @Test
    fun rotationKeepsStateAndLayout() {
        waitFor("Test tap").click()
        waitFor("Taps: 1")
        val pid = uiPid()
        device.setOrientationLandscape()
        waitFor("TecnoHandTracker")
        screenshot("landscape")
        assertInsideBars(waitFor("TecnoHandTracker").visibleBounds)
        device.setOrientationPortrait()
        waitFor("Taps: 1")
        assertEquals(pid, uiPid())
    }

    @Test
    fun backgroundAndReturnKeepsState() {
        waitFor("Test tap").click()
        waitFor("Taps: 1")
        val pid = uiPid()
        repeat(5) {
            device.pressHome()
            assertTrue(device.wait(Until.gone(By.pkg(packageName)), TIMEOUT))
            open()
            waitFor("Taps: 1")
        }
        assertEquals(pid, uiPid())
    }

    @Test
    fun backLeavesAppWithoutLosingState() {
        waitFor("Test tap").click()
        waitFor("Taps: 1")
        device.pressBack()
        assertTrue(device.wait(Until.gone(By.pkg(packageName)), TIMEOUT))
        open()
        waitFor("Taps: 1")
    }

    @Test
    fun closeAndReopenTenTimes() {
        repeat(10) { round ->
            val before = uiPid()
            closeTasks()
            assertTrue("Round $round: UI did not close", device.wait(Until.gone(By.pkg(packageName)), TIMEOUT))
            open()
            waitFor("Tracking core")
            waitFor("Taps: 0")
            assertNotEquals("Round $round: UI process was reused", before, uiPid())
        }
    }

    private fun open() {
        val intent = context.packageManager.getLaunchIntentForPackage(packageName)!!
        context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Same effect as swiping the app away in Recents. */
    private fun closeTasks() {
        context.getSystemService(ActivityManager::class.java).appTasks.forEach { it.finishAndRemoveTask() }
    }

    private fun uiPid(): Int = device.executeShellCommand("pidof $packageName:ui").trim().toInt()

    private fun waitFor(text: String): UiObject2 {
        val node = device.wait(Until.findObject(By.pkg(packageName).textStartsWith(text)), TIMEOUT)
        if (node == null) {
            screenshot("missing-${text.filter(Char::isLetterOrDigit)}")
            File(outputDir(), "window.xml").outputStream().use { device.dumpWindowHierarchy(it) }
        }
        assertNotNull("\"$text\" is not on screen or not exposed to accessibility", node)
        return node
    }

    private fun assertInsideBars(bounds: Rect) {
        val status = context.resources.getIdentifier("status_bar_height", "dimen", "android")
        val top = context.resources.getDimensionPixelSize(status)
        assertTrue("$bounds overlaps the status bar ($top px)", bounds.top >= top)
        assertTrue("$bounds leaves the screen", bounds.right <= device.displayWidth && bounds.bottom <= device.displayHeight)
    }

    private fun screenshot(name: String) {
        device.takeScreenshot(File(outputDir(), "$name-api${android.os.Build.VERSION.SDK_INT}.png"))
    }

    private fun outputDir(): File = File(context.filesDir, "test").apply { mkdirs() }

    private companion object {
        const val TIMEOUT = 60_000L // Software-rendered emulators are slow.
    }
}
