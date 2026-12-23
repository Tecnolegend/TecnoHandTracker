package com.tecnolegend.tecnohandtracker

import android.app.NotificationManager
import android.hardware.camera2.CameraManager
import android.os.Handler
import android.os.Looper
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.tecnolegend.tecnohandtracker.Tracker.State
import java.util.concurrent.ConcurrentHashMap
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** Start, pause, lock and stop, with the emulator's camera. Watches the camera from outside. */
@RunWith(AndroidJUnit4::class)
class TrackingTest {
    private val device = Device()
    private val cameras = device.context.getSystemService(CameraManager::class.java)
    private val inUse = ConcurrentHashMap.newKeySet<String>()
    private val watcher = object : CameraManager.AvailabilityCallback() {
        override fun onCameraAvailable(id: String) {
            inUse -= id
        }

        override fun onCameraUnavailable(id: String) {
            inUse += id
        }
    }

    @Before
    fun setUp() {
        device.ui.wakeUp()
        device.shell("wm dismiss-keyguard")
        device.grantPermissions()
        cameras.registerAvailabilityCallback(watcher, Handler(Looper.getMainLooper()))
        device.setSettings("""{"onboarded":true}""")
        device.ui.pressHome()
        device.open()
        device.control("Start").click()
        device.waitUntil("running, is ${Tracker.state} ${Tracker.error}") { Tracker.state == State.RUNNING }
        device.waitUntil("camera on") { inUse.isNotEmpty() }
    }

    @After
    fun tearDown() {
        device.ui.wakeUp()
        device.shell("wm dismiss-keyguard")
        Handler(Looper.getMainLooper()).post { Tracker.service?.stopTracking() }
        device.waitUntil("stopped") { Tracker.service == null }
        cameras.unregisterAvailabilityCallback(watcher)
        device.closeTasks()
    }

    private fun notification() = device.context.getSystemService(NotificationManager::class.java)
        .activeNotifications.single().notification

    @Test
    fun keepsRunningBehindOtherAppsAndStopsFromTheNotification() {
        device.screenshot("running")
        device.ui.pressHome()
        device.assertGone()
        assertEquals(State.RUNNING, Tracker.state)
        assertTrue(inUse.isNotEmpty())
        val (pause, stop) = notification().actions
        pause.actionIntent.send()
        device.waitUntil("camera off after pause") { Tracker.state == State.CAMERA_OFF && inUse.isEmpty() }
        device.waitUntil("resume offered") { notification().actions[0].title == "Resume" }
        notification().actions[0].actionIntent.send()
        device.waitUntil("camera on again") { Tracker.state == State.RUNNING && inUse.isNotEmpty() }
        stop.actionIntent.send()
        device.waitUntil("stopped") { Tracker.service == null && inUse.isEmpty() }
    }

    @Test
    fun cameraIsOffWhileTheScreenIsOff() {
        device.ui.sleep()
        device.waitUntil("camera off") { Tracker.state == State.LOCKED && inUse.isEmpty() }
        device.ui.wakeUp()
        device.shell("wm dismiss-keyguard")
        device.waitUntil("camera on again") { Tracker.state == State.RUNNING && inUse.isNotEmpty() }
    }
}
