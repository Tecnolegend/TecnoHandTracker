package com.tecnolegend.tecnohandtracker

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Matrix
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.google.mediapipe.tasks.core.logging.TasksStatsDummyLogger
import com.google.mediapipe.tasks.core.logging.TasksStatsLoggerFactory
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Real photos through the real model and the Rust engine. Photos: MediaPipe test data, Apache 2.0. */
@RunWith(AndroidJUnit4::class)
class LandmarkerTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val input = floats(Frame.INPUT_FLOATS)
    private val output = floats(Frame.OUTPUT_FLOATS)
    private val inFloats = input.asFloatBuffer()
    private val out = output.asFloatBuffer()
    private var found = false

    private fun floats(n: Int) = ByteBuffer.allocateDirect(n * 4).order(ByteOrder.nativeOrder())

    private fun photo(name: String): Bitmap {
        val assets = InstrumentationRegistry.getInstrumentation().context.assets
        return assets.open(name).use(BitmapFactory::decodeStream).copy(Bitmap.Config.ARGB_8888, false)
    }

    private fun landmarker(detector: Detector = Detector.OWN) =
        Landmarker(context, input, 120, DetectorChoice(detector)) { hand, ns ->
            Log.i("LandmarkerTest", "$detector took ${ns / 1_000_000} ms")
            found = hand
        }

    private var time = 0L

    private fun Landmarker.detect(photo: Bitmap, rotation: Int) {
        val bytes = ByteBuffer.allocateDirect(photo.byteCount).also(photo::copyPixelsToBuffer)
        time += 33_333_333L
        detect(CameraPicture(bytes, photo.rowBytes, photo.width, photo.height, rotation, time))
    }

    @Test
    fun usageStatisticsAreOff() {
        val logger = TasksStatsLoggerFactory.create(context, "test", "test")
        assertEquals(TasksStatsDummyLogger::class.java, logger.javaClass)
    }

    @Test
    fun photosTriggerTheRightGesture() = photosTrigger(Detector.OWN)

    @Test
    fun photosTriggerTheRightGestureWithTheCompactModel() = photosTrigger(Detector.COMPACT)

    @Test
    fun photosTriggerTheRightGestureWithMediaPipe() = photosTrigger(Detector.CPU)

    private fun photosTrigger(detector: Detector) = landmarker(detector).use { landmarker ->
        for ((name, action) in listOf("thumb_up.jpg" to Frame.BACK, "victory.jpg" to Frame.RECENTS, "fist.jpg" to Frame.PAUSE_RESUME)) {
            val photo = photo(name)
            landmarker.detect(photo, 0)
            assertTrue("No hand in $name", found)
            assertEquals(detector, landmarker.detector)
            val engine = NativeCore.create(input, output, "")
            val fired = (1..90).firstNotNullOfOrNull { i ->
                NativeCore.process(engine, true, i * 33_333_333L, photo.width, photo.height, 0)
                out.get(Frame.ACTION).toInt().takeIf { out.get(Frame.EVENT).toInt() == Frame.TRIGGER }
            }
            NativeCore.destroy(engine)
            assertEquals(name, action, fired)
        }
    }

    /** The cursor must land in the same place however the sensor is mounted. */
    @Test
    fun rotatedCamerasGiveTheSameFingertip() {
        val own = tips(Detector.OWN)
        val mediaPipe = tips(Detector.CPU)
        for ((x, y) in own + mediaPipe) {
            assertEquals("$own $mediaPipe", own[0].first, x, 0.04f)
            assertEquals("$own $mediaPipe", own[0].second, y, 0.04f)
        }
    }

    private fun tips(detector: Detector): List<Pair<Float, Float>> {
        val upright = photo("pointing_up.jpg")
        val engine = NativeCore.create(input, output, "")
        val tips = listOf(0, 90, 180, 270).map { rotation ->
            val turn = Matrix().apply { postRotate(-rotation.toFloat()) }
            val sensor = Bitmap.createBitmap(upright, 0, 0, upright.width, upright.height, turn, true)
                .copy(Bitmap.Config.ARGB_8888, false)
            // A new one each time: it looks for the hand near its last place, and no camera turns
            // between two pictures.
            landmarker(detector).use { it.detect(sensor, rotation) }
            assertTrue("No hand at $rotation", found)
            NativeCore.process(engine, true, time, sensor.width, sensor.height, rotation)
            out.get(Frame.TIP_X) to out.get(Frame.TIP_Y)
        }
        NativeCore.destroy(engine)
        return tips
    }

    /**
     * A hand that moves on while the detector still works on the first picture: the cursor has to
     * keep up, whichever way the sensor is mounted.
     */
    @Test
    fun theCursorFollowsWhileTheDetectorIsBusy() {
        val photo = photo("pointing_up.jpg")
        landmarker().use { it.detect(photo, 0) }
        assertTrue(found)
        val points = FloatArray(Frame.INPUT_FLOATS).also { inFloats.duplicate().get(it) }
        for (rotation in listOf(0, 270)) {
            val turn = Matrix().apply { postRotate(-rotation.toFloat()) }
            val width = if (rotation == 0) photo.width else photo.height
            val height = if (rotation == 0) photo.height else photo.width
            fun picture(x: Float): ByteBuffer {
                val moved = Bitmap.createBitmap(photo.width, photo.height, Bitmap.Config.ARGB_8888)
                Canvas(moved).drawBitmap(photo, x, 0f, null)
                val sensor = Bitmap.createBitmap(moved, 0, 0, photo.width, photo.height, turn, true)
                return ByteBuffer.allocateDirect(sensor.byteCount).also(sensor::copyPixelsToBuffer)
            }
            /** What the detector finds in picture [n]. */
            fun putHand(n: Int) {
                for (i in 0 until Frame.LANDMARK_COUNT) {
                    val x = points[i * 2] + n * 0.02f
                    val y = points[i * 2 + 1]
                    // The picture is turned back, so the points are too.
                    inFloats.put(i * 2, if (rotation == 0) x else 1 - y)
                    inFloats.put(i * 2 + 1, if (rotation == 0) y else x)
                }
            }
            val engine = NativeCore.create(input, output, "")
            val step = photo.width * 0.02f
            fun time(i: Int) = (i + 1) * 33_333_333L
            fun follow(i: Int, x: Float) =
                NativeCore.follow(engine, time(i), picture(x), width * 4, width, height, rotation)
            assertFalse("Nothing to follow yet", follow(0, 0f))
            for (i in 1..3) follow(i, i * step)
            // The cursor waits until the finger has pointed three times.
            for (n in 0..2) {
                putHand(n)
                assertTrue("Ahead at $rotation", NativeCore.process(engine, true, time(n), width, height, rotation))
            }
            val before = out.get(Frame.X)
            var ns = 0L
            for (i in 4..9) {
                val next = picture(i * step)
                val from = System.nanoTime()
                assertTrue(
                    "Followed at $rotation, $i",
                    NativeCore.follow(engine, time(i), next, width * 4, width, height, rotation),
                )
                ns = System.nanoTime() - from
            }
            Log.i("LandmarkerTest", "Following ${width}x$height takes ${ns / 1000} us")
            NativeCore.destroy(engine)
            val moved = before - out.get(Frame.X)
            // Mirrored: the hand went right in the picture, so the cursor goes left.
            assertTrue("Moved $moved at $rotation", moved > 0.08f)
        }
    }

    /** Every one finds hands, also while and after one replaces the other. */
    @Test
    fun changingTheDetectorLosesNoPicture() {
        var hands = 0
        var chosen: Detector? = null
        val choice = DetectorChoice(warmUp = 0, pictures = 2)
        Landmarker(context, input, 120, choice, { chosen = it }) { hand, _ -> if (hand) hands++ }.use {
            val photo = photo("victory.jpg")
            val used = LinkedHashSet<Detector>()
            var pictures = 0
            while (!choice.isDone && pictures < 12) {
                it.detect(photo, 0)
                pictures++
                it.detector?.let { d -> used += d }
            }
            it.detect(photo, 0)
            assertTrue("$used", used.containsAll(listOf(Detector.COMPACT, Detector.CPU)))
            assertEquals(choice.current, chosen)
            assertEquals(pictures + 1, hands)
        }
    }

    @Test
    fun anEmptyPictureHasNoHand() = landmarker().use { landmarker ->
        val empty = Bitmap.createBitmap(640, 480, Bitmap.Config.ARGB_8888)
        landmarker.detect(empty, 0)
        assertTrue(!found)
        assertEquals(Detector.OWN, landmarker.detector)
    }
}
