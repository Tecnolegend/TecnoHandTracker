package com.tecnolegend.tecnohandtracker

import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.accessibility.AccessibilityEvent
import android.view.WindowManager
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import java.nio.FloatBuffer
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The accessibility service on a real system: feeds it frames like the camera thread does and
 * checks what arrives in another window.
 */
@RunWith(AndroidJUnit4::class)
class ControlTest {
    private val device = Device()
    private lateinit var scenario: ActivityScenario<TouchLogActivity>
    private lateinit var log: TouchLogActivity
    private val frame = FloatBuffer.allocate(Frame.OUTPUT_FLOATS)
    private val screen = device.context.getSystemService(WindowManager::class.java).maximumWindowMetrics.bounds

    @Before
    fun setUp() {
        device.ui.wakeUp()
        device.setControlService(true)
        scenario = ActivityScenario.launch(TouchLogActivity::class.java)
        scenario.moveToState(Lifecycle.State.RESUMED)
        scenario.onActivity { log = it }
        device.waitUntil("window ready") { log.hasWindowFocus() }
        SystemClock.sleep(1000)
    }

    @After
    fun tearDown() {
        scenario.close()
        device.setControlService(false)
    }

    private fun send(event: Int, x: Float, y: Float, action: Int = 0, flingX: Float = 0f, flingY: Float = 0f) {
        frame.put(Frame.X, x)
        frame.put(Frame.Y, y)
        frame.put(Frame.TOUCH_X, x)
        frame.put(Frame.TOUCH_Y, y)
        frame.put(Frame.FLING_X, flingX)
        frame.put(Frame.FLING_Y, flingY)
        frame.put(Frame.VISIBLE, 1f)
        frame.put(Frame.EVENT, event.toFloat())
        frame.put(Frame.ACTION, action.toFloat())
        Tracker.control!!.onFrame(frame, SystemClock.elapsedRealtimeNanos())
        SystemClock.sleep(33)
    }

    private fun actions() = log.touches.toList().map { it.action }

    @Test
    fun tapLandsWhereTheCursorIs() {
        send(Frame.NONE, 0.5f, 0.6f)
        send(Frame.TAP, 0.5f, 0.6f)
        device.waitUntil("tap") { MotionEvent.ACTION_UP in actions() }
        val down = log.touches.first()
        assertEquals(screen.width() * 0.5f, down.x, 2f)
        assertEquals(screen.height() * 0.6f, down.y, 2f)
        device.waitUntil("click") { log.clicks == 1 }
        device.screenshot("cursor")
    }

    @Test
    fun holdingStillIsALongPress() {
        send(Frame.DOWN, 0.5f, 0.5f)
        repeat(60) { send(Frame.NONE, 0.5f, 0.5f) }
        send(Frame.UP, 0.5f, 0.5f)
        device.waitUntil("up") { MotionEvent.ACTION_UP in actions() }
        device.waitUntil("long press") { log.longClicks == 1 }
        assertEquals(0, log.clicks)
        assertEquals(1, log.touches.count { it.action == MotionEvent.ACTION_DOWN })
    }

    @Test
    fun draggingIsOneContinuousTouch() {
        send(Frame.DOWN, 0.5f, 0.7f)
        for (i in 1..20) send(Frame.MOVE, 0.5f, 0.7f - i * 0.02f)
        send(Frame.UP, 0.5f, 0.3f)
        device.waitUntil("up") { MotionEvent.ACTION_UP in actions() }
        assertEquals("${actions()}", 1, log.touches.count { it.action == MotionEvent.ACTION_DOWN })
        assertTrue("${actions()}", MotionEvent.ACTION_CANCEL !in actions())
        assertEquals(screen.height() * 0.3f, log.touches.last().y, 4f)
        assertEquals("A drag must not click", 0, log.clicks)
    }

    /** What turns a home screen page: sideways, and still quick when the finger leaves near the edge. */
    @Test
    fun aSideSwipeLeavesTheScreenMoving() {
        send(Frame.DOWN, 0.5f, 0.4f)
        for (i in 1..4) send(Frame.MOVE, 0.5f - i * 0.095f, 0.4f)
        send(Frame.UP, 0.12f, 0.4f, flingX = -2f)
        device.waitUntil("up") { MotionEvent.ACTION_UP in actions() }
        val way = log.touches.map { "${it.action} ${it.x} ${it.time - log.touches[0].time}" }
        assertEquals("$way", 0f, log.touches.last().x, 6f)
        assertTrue(log.touches.all { abs(it.y - screen.height() * 0.4f) < 6f })
        assertTrue("${actions()}", MotionEvent.ACTION_CANCEL !in actions())
    }

    /** What scrolling with the index finger sends, twice in a row. */
    @Test
    fun aFlickLeavesTheScreenMovingAndCanBeRepeated() {
        for (stroke in 1..2) {
            log.touches.clear()
            send(Frame.DOWN, 0.5f, 0.6f)
            for (i in 1..4) send(Frame.MOVE, 0.5f, 0.6f - i * 0.03f)
            send(Frame.UP, 0.5f, 0.48f, flingY = -1f)
            device.waitUntil("up") { MotionEvent.ACTION_UP in actions() }
            // One screen per second for 80 ms after the last position.
            // Android may report it 8 ms ahead. A slow device plays all 0.2 screens of the way
            // in those 80 ms: 0.02 screens ahead.
            val end = log.touches.last().y / screen.height()
            assertTrue("stroke $stroke ended at $end", end in 0.375f..0.405f)
            assertTrue("${actions()}", MotionEvent.ACTION_CANCEL !in actions())
        }
        // Clicks are not checked: this page is one big button that does not scroll, and Android
        // clicks such a button after a real finger's swipe too.
    }

    @Test
    fun cancelDoesNotClick() {
        send(Frame.DOWN, 0.5f, 0.5f)
        send(Frame.CANCEL, 0.5f, 0.5f)
        device.waitUntil("end") { actions().any { it == MotionEvent.ACTION_UP || it == MotionEvent.ACTION_CANCEL } }
        SystemClock.sleep(300)
        assertEquals(0, log.clicks)
        assertEquals(0, log.longClicks)
    }

    @Test
    fun trackingStoppedLiftsTheFinger() {
        send(Frame.DOWN, 0.5f, 0.5f)
        InstrumentationRegistry.getInstrumentation().runOnMainSync { Tracker.control!!.onTrackingStopped() }
        device.waitUntil("up") { actions().any { it == MotionEvent.ACTION_UP || it == MotionEvent.ACTION_CANCEL } }
    }

    @Test
    fun aRealFingerStillWorksAndWins() {
        send(Frame.NONE, 0.5f, 0.5f)
        device.ui.click(screen.width() / 2, screen.height() / 2)
        device.waitUntil("real tap") { log.clicks == 1 }
        send(Frame.TAP, 0.5f, 0.5f) // Right after a real touch: ignored.
        SystemClock.sleep(400)
        assertEquals(1, log.clicks)
        SystemClock.sleep(600)
        send(Frame.TAP, 0.5f, 0.5f)
        device.waitUntil("hand tap") { log.clicks == 2 }
    }

    @Test
    fun homeLeavesTheApp() {
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.HOME)
        device.assertGone()
    }

    /** Slower, so screenshots catch the wave on its way. */
    private fun withSlowAnimations(test: () -> Unit) {
        device.shell("settings put global animator_duration_scale 10")
        try {
            SystemClock.sleep(500)
            test()
        } finally {
            device.shell("settings put global animator_duration_scale 1")
            device.setSettings("""{"onboarded":true}""")
        }
    }

    private fun assertWave(name: String) {
        device.waitUntil("$name wave") { Tracker.control!!.isWavePlaying }
        device.screenshot(name)
        device.waitUntil("$name wave gone") { !Tracker.control!!.isWavePlaying }
    }

    @Test
    fun homePlaysTheClosingWave() = withSlowAnimations {
        send(Frame.TRIGGER, 0.5f, 0.4f, Frame.HOME)
        assertWave("closing")
        device.assertGone()
    }

    @Test
    fun openingAnAppPlaysTheOpeningWave() = withSlowAnimations {
        send(Frame.NONE, 0.5f, 0.4f)
        device.ui.pressHome()
        device.assertGone()
        SystemClock.sleep(1000)
        device.instrument { Tracker.setState(Tracker.State.RUNNING) }
        try {
            device.context.startActivity(
                Intent(device.context, TouchLogActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            assertWave("opening")
        } finally {
            device.instrument { Tracker.setState(Tracker.State.STOPPED) }
        }
    }

    @Test
    fun reducedMotionPlaysNoWave() = withSlowAnimations {
        device.setSettings("""{"onboarded":true,"reduce_motion":true}""")
        SystemClock.sleep(300)
        send(Frame.TRIGGER, 0.5f, 0.4f, Frame.HOME)
        val end = SystemClock.uptimeMillis() + 3000
        while (SystemClock.uptimeMillis() < end) assertTrue(!Tracker.control!!.isWavePlaying)
        device.assertGone()
    }

    /** The pictures are for a person to look at; the test only makes sure that every style draws. */
    @Test
    fun everyCursorStyleDraws() {
        for ((shape, color) in listOf("ring" to 0xE50914, "dot" to 0x19C8FF, "arrow" to 0xFFFFFF, "cross" to 0x2BD576, "target" to 0xFFD400)) {
            device.setSettings("""{"onboarded":true,"cursor":{"shape":"$shape","color":$color,"size":1.8}}""")
            for (i in 1..5) send(Frame.NONE, 0.5f, 0.4f)
            SystemClock.sleep(500)
            device.screenshot("cursor-$shape")
        }
        device.setSettings("""{"onboarded":true}""")
    }

    @Test
    fun theHandIsDrawnOnlyWhileSwitchedOn() {
        val label = { Tracker.control!!.handLabel }
        send(Frame.NONE, 0.5f, 0.5f)
        SystemClock.sleep(300)
        assertEquals(null, label())
        device.setSettings("""{"onboarded":true,"show_hand":true}""")
        for (i in 0 until Frame.LANDMARK_COUNT) {
            // Every finger is a column of four points above the wrist.
            val finger = (i - 1) / 4
            val along = (i - 1) % 4
            frame.put(Frame.LANDMARKS + i * 2, if (i == 0) 0.5f else 0.25f + finger * 0.12f)
            frame.put(Frame.LANDMARKS + i * 2 + 1, if (i == 0) 0.9f else 0.6f - along * 0.1f)
        }
        for ((grip, name) in listOf(0 to "Pointing", 1 to "Click or drag", 2 to "Scroll down", 3 to "Scroll up")) {
            frame.put(Frame.GRIP, grip.toFloat())
            send(Frame.NONE, 0.5f, 0.5f)
            device.waitUntil(name) { label() == name }
        }
        device.screenshot("hand")
        frame.put(Frame.PINCH_DISTANCE, -1f)
        send(Frame.NONE, 0.5f, 0.5f)
        device.waitUntil("no hand") { label() == "No hand" }
        device.setSettings("""{"onboarded":true}""")
        device.waitUntil("hidden") { label() == null }
    }

    private fun withAutoAim(test: (ControlService) -> Unit) {
        val control = Tracker.control!!
        device.instrument { Tracker.setState(Tracker.State.RUNNING) }
        try {
            device.setSettings("""{"onboarded":true,"auto_aim":true}""")
            test(control)
        } finally {
            device.instrument { Tracker.setState(Tracker.State.STOPPED) }
            device.setSettings("""{"onboarded":true}""")
        }
    }

    /** The page is one big button. Off means that nothing is looked at, not only that it is ignored. */
    @Test
    fun autoAimFindsButtonsOnlyWhileSwitchedOn() {
        val control = Tracker.control!!
        for (i in 1..3) send(Frame.NONE, 0.5f, 0.4f)
        assertEquals(AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED, control.serviceInfo.eventTypes)
        assertEquals(0, control.aimTargets.size)
        withAutoAim {
            send(Frame.NONE, 0.5f, 0.4f)
            device.waitUntil("a button") { control.aimTargets.isNotEmpty() }
            val (left, _, right, bottom) = control.aimTargets.toList()
            assertEquals(0f, left, 0.01f)
            assertEquals(1f, right, 0.01f)
            assertTrue("$bottom", bottom in 0.8f..1.01f)
        }
        assertEquals(0, control.aimTargets.size)
        assertEquals(AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED, control.serviceInfo.eventTypes)
    }

    @Test
    fun autoAimFindsTheIconsOfTheHomeScreen() = withAutoAim { control ->
        device.ui.pressHome()
        device.assertGone()
        device.waitUntil("icons, found ${control.aimTargets.size / 4}") {
            send(Frame.NONE, 0.5f, 0.4f)
            control.aimTargets.size >= 4 * 4
        }
        Log.i("ControlTest", "Auto aim: ${control.aimTargets.size / 4} targets in ${control.aimScanMs} ms")
        // Frames the last one, for a person to look at.
        val icon = control.aimTargets.toList().takeLast(4)
        for (i in 0 until 4) frame.put(Frame.TARGET_LEFT + i, icon[i])
        for (i in 1..5) send(Frame.NONE, (icon[0] + icon[2]) / 2, (icon[1] + icon[3]) / 2)
        SystemClock.sleep(500)
        device.screenshot("auto-aim")
    }

    @Test
    fun backArrives() {
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.BACK)
        device.waitUntil("back") { log.backs == 1 }
    }

    @Test
    fun recentsAndNotificationsOpen() {
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.NOTIFICATIONS)
        val shade = Until.hasObject(By.res("com.android.systemui", "notification_stack_scroller"))
        assertTrue(device.ui.wait(shade, Device.TIMEOUT))
        device.ui.pressBack()
        device.waitUntil("shade closed") { log.hasWindowFocus() }
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.RECENTS)
        device.waitUntil("recents") { !log.hasWindowFocus() }
    }

    @Test
    fun aPageMovesAndStops() {
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.PAGE_DOWN)
        device.waitUntil("lifted") { actions().lastOrNull() == MotionEvent.ACTION_UP }
        val touches = log.touches.toList()
        assertEquals(1, touches.count { it.action == MotionEvent.ACTION_DOWN })
        assertEquals(-0.56f, (touches.last().y - touches.first().y) / screen.height(), 0.03f)
        assertTrue(abs(touches.last().x - touches.first().x) < 3)
        // It rests before it lifts, so nothing goes on rolling. Apps take 40 ms without movement as standing still.
        val end = touches.last().y
        val way = touches.joinToString { "${it.action} ${it.y} ${it.time - touches[0].time}" }
        Log.i("ControlTest", "Page: $way")
        assertTrue(way, touches.last().time - touches[touches.size - 2].time >= 100)
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.PAGE_UP)
        device.waitUntil("back up") { actions().count { it == MotionEvent.ACTION_UP } == 2 }
        assertTrue(log.touches.last().y > end)
    }

    @Test
    fun theNextPageIsSwipedIn() {
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.NEXT_PAGE)
        device.waitUntil("lifted") { actions().lastOrNull() == MotionEvent.ACTION_UP }
        val touches = log.touches.toList()
        assertEquals(-0.56f, (touches.last().x - touches.first().x) / screen.width(), 0.03f)
        // Clicks are not counted: a plain view like this one clicks after every quick swipe, a real finger too.
        assertTrue(touches.last().time - touches.first().time < 400)
    }

    @Test
    fun volumeChangesByOneStep() {
        val audio = device.context.getSystemService(AudioManager::class.java)
        val now = { audio.getStreamVolume(AudioManager.STREAM_MUSIC) }
        // The first press may only bring up the control.
        val before = now()
        repeat(2) { send(Frame.TRIGGER, 0.5f, 0.5f, Frame.VOLUME_DOWN) }
        device.waitUntil("quieter") { now() < before }
        val low = now()
        repeat(2) { send(Frame.TRIGGER, 0.5f, 0.5f, Frame.VOLUME_UP) }
        device.waitUntil("louder") { now() > low }
    }

    @Test
    fun mediaKeysReachThePlayer() {
        val keys = CopyOnWriteArrayList<Int>()
        val rate = 44_100
        val track = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
            .setAudioFormat(
                AudioFormat.Builder().setSampleRate(rate).setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build(),
            )
            .setBufferSizeInBytes(rate * 2).setTransferMode(AudioTrack.MODE_STATIC).build()
        lateinit var session: MediaSession
        device.instrument {
            session = MediaSession(device.context, "test")
            session.setCallback(object : MediaSession.Callback() {
                override fun onMediaButtonEvent(intent: Intent): Boolean {
                    @Suppress("DEPRECATION") // The new call needs Android 13.
                    val key = intent.getParcelableExtra<KeyEvent>(Intent.EXTRA_KEY_EVENT)!!
                    if (key.action == KeyEvent.ACTION_DOWN) keys += key.keyCode
                    return true
                }
            })
            val playing = PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY_PAUSE)
                .setState(PlaybackState.STATE_PLAYING, 0, 1f).build()
            session.setPlaybackState(playing)
            session.isActive = true
        }
        try {
            // Android sends the keys to the app that really played something.
            track.write(ShortArray(rate), 0, rate)
            track.setLoopPoints(0, rate, -1)
            track.play()
            SystemClock.sleep(2000)
            for (action in listOf(Frame.PLAY_PAUSE, Frame.NEXT_TRACK, Frame.PREVIOUS_TRACK)) {
                send(Frame.TRIGGER, 0.5f, 0.5f, action)
            }
            device.waitUntil("three keys, got $keys") { keys.size == 3 }
            val wanted =
                listOf(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, KeyEvent.KEYCODE_MEDIA_NEXT, KeyEvent.KEYCODE_MEDIA_PREVIOUS)
            assertEquals(wanted, keys.toList())
        } finally {
            track.release()
            session.release()
        }
    }

    @Test
    fun aScreenshotIsSaved() {
        val count = { device.shell("ls /sdcard/Pictures/Screenshots").lines().count { it.endsWith(".png") } }
        val before = count()
        send(Frame.TRIGGER, 0.5f, 0.5f, Frame.SCREENSHOT)
        device.waitUntil("a new picture") { count() > before }
    }
}
