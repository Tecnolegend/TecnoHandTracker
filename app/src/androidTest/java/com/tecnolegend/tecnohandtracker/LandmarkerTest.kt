package com.tecnolegend.tecnohandtracker

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.google.mediapipe.tasks.core.Delegate
import com.google.mediapipe.tasks.core.logging.TasksStatsDummyLogger
import com.google.mediapipe.tasks.core.logging.TasksStatsLoggerFactory
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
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

    private fun landmarker() = Landmarker(context, timeoutSeconds = 120) { result, ns ->
        Log.i("LandmarkerTest", "Inference ${ns / 1_000_000} ms")
        found = result != null
        result?.let { Frame.putHand(inFloats, it) }
    }

    @Test
    fun usageStatisticsAreOff() {
        val logger = TasksStatsLoggerFactory.create(context, "test", "test")
        assertEquals(TasksStatsDummyLogger::class.java, logger.javaClass)
    }

    @Test
    fun photosTriggerTheRightGesture() = landmarker().use { landmarker ->
        for ((name, action) in listOf("thumb_up.jpg" to Frame.BACK, "victory.jpg" to Frame.RECENTS, "fist.jpg" to Frame.PAUSE_RESUME)) {
            val photo = photo(name)
            landmarker.detect(photo, 0)
            assertTrue("No hand in $name", found)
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
        val upright = photo("pointing_up.jpg")
        val engine = NativeCore.create(input, output, "")
        var time = 0L
        val tips = listOf(0, 90, 180, 270).map { rotation ->
            val turn = Matrix().apply { postRotate(-rotation.toFloat()) }
            val sensor = Bitmap.createBitmap(upright, 0, 0, upright.width, upright.height, turn, true)
                .copy(Bitmap.Config.ARGB_8888, false)
            // A new one each time: it looks for the hand near its last place, and no camera turns
            // between two pictures.
            landmarker().use { it.detect(sensor, rotation) }
            assertTrue("No hand at $rotation", found)
            time += 33_333_333L
            NativeCore.process(engine, true, time, sensor.width, sensor.height, rotation)
            out.get(Frame.TIP_X) to out.get(Frame.TIP_Y)
        }
        NativeCore.destroy(engine)
        for ((x, y) in tips) {
            assertEquals("$tips", tips[0].first, x, 0.04f)
            assertEquals("$tips", tips[0].second, y, 0.04f)
        }
    }

    /**
     * Hands are found while and after the model is loaded again for the other delegate. The emulator
     * has no usable GPU, so this starts on the CPU and claims that the GPU was faster.
     */
    @Test
    fun changingTheDelegateLosesNoPicture() {
        var hands = 0
        val choice = DelegateChoice(gpuMs = 0.001f, pictures = 1)
        Landmarker(context, 120, choice) { result, _ -> if (result != null) hands++ }.use {
            it.prepare(Delegate.CPU)
            val photo = photo("victory.jpg")
            var pictures = 0
            while (!choice.isDone && pictures < 60) {
                it.detect(photo, 0)
                pictures++
            }
            assertEquals(6, pictures)
            repeat(2) { _ -> it.detect(photo, 0) }
            assertEquals(8, hands)
        }
    }

    @Test
    fun anEmptyPictureHasNoHand() = landmarker().use { landmarker ->
        val empty = Bitmap.createBitmap(640, 480, Bitmap.Config.ARGB_8888)
        landmarker.detect(empty, 0)
        assertTrue(!found)
        assertNotNull(landmarker.delegate)
    }
}
