package com.tecnolegend.tecnohandtracker

import android.graphics.Rect
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** The activity, its process and the screens. Finding a control also proves TalkBack can. */
@RunWith(AndroidJUnit4::class)
class LifecycleTest {
    private val device = Device()

    @Before
    fun launch() {
        device.ui.wakeUp()
        // Only if needed: on a slow device a late Home press would cover the app opened below.
        if (device.ui.currentPackageName != device.ui.launcherPackageName) device.ui.pressHome()
        device.setSettings("""{"onboarded":true}""")
        device.open()
        device.control("Start")
    }

    @After
    fun reset() {
        device.ui.setOrientationNatural()
        device.ui.unfreezeRotation()
        device.closeTasks()
    }

    @Test
    fun screensRunInTheirOwnProcess() {
        assertNotEquals(uiPid(), android.os.Process.myPid())
        device.screenshot("home")
    }

    @Test
    fun everyPageOpens() {
        for ((link, text) in listOf(
            "Guide" to "Move the cursor",
            "Calibrate" to "It takes about 20 seconds",
            "Settings" to "Sensitivity",
        )) {
            device.press(link)
            device.text(text)
            device.screenshot("page-$link")
            device.ui.pressBack()
            device.control("Start")
        }
    }

    @Test
    fun aSettingReachesTheTrackingProcess() {
        device.press("Settings")
        device.press("Left")
        val settings = Tracker.settings(device.context)
        device.waitUntil("saved") { "\"left\"" in settings.json }
    }

    @Test
    fun contentStaysOutOfSystemBars() = assertInsideBars()

    @Test
    fun rotationKeepsPageAndLayout() {
        device.press("Guide")
        device.text("Move the cursor")
        val pid = uiPid()
        device.ui.setOrientationLandscape()
        device.control("Back")
        device.screenshot("landscape")
        device.ui.setOrientationPortrait()
        device.text("Move the cursor")
        assertEquals(pid, uiPid())
    }

    @Test
    fun backgroundAndReturnKeepsPage() {
        device.press("Settings")
        device.text("Sensitivity")
        val pid = uiPid()
        repeat(5) {
            device.ui.pressHome()
            device.assertGone()
            device.open()
            device.text("Sensitivity")
        }
        assertEquals(pid, uiPid())
    }

    @Test
    fun backLeavesFromHomeWithoutClosing() {
        val pid = uiPid()
        device.ui.pressBack()
        device.assertGone()
        device.open()
        device.control("Start")
        assertEquals(pid, uiPid())
    }

    @Test
    fun closeAndReopenTenTimes() {
        repeat(10) { round ->
            val before = uiPid()
            device.closeTasks()
            device.assertGone()
            device.open()
            device.control("Start")
            assertNotEquals("Round $round: UI process was reused", before, uiPid())
        }
    }

    /** Android may start the app again before it has closed the old one. */
    @Test
    fun reopeningAtOnceDoesNotHang() {
        repeat(5) {
            device.closeTasks()
            device.open()
            device.control("Start")
        }
        device.press("Guide")
        device.text("Move the cursor")
    }

    private fun uiPid(): Int = device.shell("pidof ${device.packageName}:ui").toInt()

    private fun assertInsideBars() {
        val bounds: Rect = device.text("TecnoHandTracker").visibleBounds
        val resources = device.context.resources
        val status = resources.getIdentifier("status_bar_height", "dimen", "android")
        val top = resources.getDimensionPixelSize(status)
        assertTrue("$bounds overlaps the status bar ($top px)", bounds.top >= top)
        assertTrue("$bounds leaves the screen", bounds.right <= device.ui.displayWidth)
    }
}
