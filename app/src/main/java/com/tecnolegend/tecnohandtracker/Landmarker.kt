package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Log
import androidx.core.graphics.createBitmap
import com.google.mediapipe.framework.image.BitmapImageBuilder
import com.google.mediapipe.tasks.core.BaseOptions
import com.google.mediapipe.tasks.core.Delegate
import com.google.mediapipe.tasks.vision.core.ImageProcessingOptions
import com.google.mediapipe.tasks.vision.core.RunningMode
import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarker
import java.nio.ByteBuffer
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import java.util.zip.ZipInputStream

/** An RGBA picture in a direct buffer. [rotation] is the clockwise turn that makes it upright. */
class CameraPicture(
    var bytes: ByteBuffer,
    var stride: Int = 0,
    var width: Int = 0,
    var height: Int = 0,
    var rotation: Int = 0,
    var timeNs: Long = 0L,
)

/**
 * Finds the hand in one picture at a time. Writes it to [hand], laid out as the input in [Frame],
 * and then calls [onResult] with whether there was one and the time it took in nanoseconds.
 *
 * All functions are for one and the same thread.
 */
class Landmarker(
    private val context: Context,
    private val hand: ByteBuffer,
    /** Only for a stuck graph. The first run is slow while the GPU compiles the model. */
    private val timeoutSeconds: Long = 20,
    private val choice: DetectorChoice = DetectorChoice(),
    /** Called once, when the choice is final. */
    private val onChosen: (Detector) -> Unit = {},
    private val onResult: (found: Boolean, inferenceNs: Long) -> Unit,
) : AutoCloseable {
    private interface Finder : AutoCloseable {
        fun find(picture: CameraPicture): Boolean

        /** See `grain.rs`. */
        val grain: Float
    }

    private val boost = Boost(context)
    private var boosted = false
    private var finder: Finder? = null

    /** The one in use, or null before the first picture. */
    @Volatile
    var detector: Detector? = null
        private set

    val grain: Float get() = finder?.grain ?: 0f

    /** Loads the model. Slow, especially on the GPU. */
    private fun prepare(): Finder {
        while (true) {
            finder?.let { return it }
            val wanted = choice.current
            try {
                boost.prepare()
                boosted = false
                finder = if (wanted.isOwn) Own(wanted) else MediaPipe(wanted)
                detector = wanted
            } catch (e: RuntimeException) {
                Log.w(TAG, "$wanted does not work", e)
                choice.failed()
            }
        }
    }

    fun detect(picture: CameraPicture) {
        val (found, elapsed) = try {
            run(prepare(), picture)
        } catch (e: RuntimeException) {
            Log.w(TAG, "$detector failed, trying another one", e)
            close()
            choice.failed()
            run(prepare(), picture)
        }
        onResult(found, elapsed)
        if (found) chooseFastest(elapsed / 1e6f)
    }

    private fun run(finder: Finder, picture: CameraPicture): Pair<Boolean, Long> {
        val from = System.nanoTime()
        val found = finder.find(picture)
        val elapsed = System.nanoTime() - from
        // Some threads only start with the first picture.
        if (boosted) boost.report(elapsed) else boost.start()
        boosted = true
        return found to elapsed
    }

    private fun chooseFastest(ms: Float) {
        if (choice.isDone) return
        choice.add(ms)
        if (choice.current != detector) {
            Log.i(TAG, "Changing from $detector, which took $ms ms, to ${choice.current}")
            close()
            prepare()
        }
        if (choice.isDone) onChosen(choice.current)
    }

    override fun close() {
        boost.close()
        try {
            finder?.close()
        } catch (e: RuntimeException) {
            Log.w(TAG, "Closing $detector failed", e)
        }
        finder = null
        detector = null
    }

    /** Our analyzer, see `rust/analyzer`. */
    private inner class Own(detector: Detector) : Finder {
        private val handle: Long

        init {
            val models = readModels()
            val points = if (detector.isExact) {
                checkNotNull(models[POINTS])
            } else {
                context.assets.open(COMPACT_POINTS).use { direct(it.readBytes()) }
            }
            handle = NativeCore.createAnalyzer(checkNotNull(models[FINDER]), points)
        }

        override val grain get() = NativeCore.analyzerGrain(handle)

        override fun find(picture: CameraPicture) = NativeCore.analyze(
            handle, picture.timeNs, picture.bytes, picture.stride, picture.width, picture.height, picture.rotation, hand,
        )

        override fun close() = NativeCore.destroyAnalyzer(handle)

        /** The two models inside MediaPipe's file, which is a zip file. */
        private fun readModels(): Map<String, ByteBuffer> = context.assets.open(MODEL).use { file ->
            ZipInputStream(file).use { zip ->
                generateSequence { zip.nextEntry }.associate { it.name to direct(zip.readBytes()) }
            }
        }

        private fun direct(bytes: ByteArray): ByteBuffer = ByteBuffer.allocateDirect(bytes.size).put(bytes)
    }

    private inner class MediaPipe(detector: Detector) : Finder {
        private val done = Semaphore(0)
        private val rotations = HashMap<Int, ImageProcessingOptions>()
        private val floats = hand.asFloatBuffer()
        private var lastTimestamp = 0L
        private var bitmap: Bitmap? = null
        private var pixels: ByteBuffer? = null

        @Volatile private var found = false
        @Volatile private var failure: RuntimeException? = null
        private val landmarker: HandLandmarker

        override var grain = 0f
            private set

        init {
            val base = BaseOptions.builder()
                .setModelAssetPath(MODEL)
                .setDelegate(if (detector == Detector.GPU) Delegate.GPU else Delegate.CPU)
                .build()
            val options = HandLandmarker.HandLandmarkerOptions.builder()
                .setBaseOptions(base)
                .setRunningMode(RunningMode.LIVE_STREAM)
                .setNumHands(1)
                .setResultListener { result, _ ->
                    found = result.landmarks().isNotEmpty()
                    if (found) Frame.putHand(floats, result)
                    done.release()
                }
                .setErrorListener {
                    failure = it
                    done.release()
                }
                .build()
            landmarker = HandLandmarker.createFromOptions(context, options)
        }

        override fun find(picture: CameraPicture): Boolean {
            val options = rotations.getOrPut(picture.rotation) {
                ImageProcessingOptions.builder().setRotationDegrees(picture.rotation).build()
            }
            // MediaPipe needs strictly increasing timestamps.
            lastTimestamp = maxOf(lastTimestamp + 1, SystemClock.uptimeMillis())
            done.drainPermits()
            failure = null
            landmarker.detectAsync(BitmapImageBuilder(cleaned(picture)).build(), options, lastTimestamp)
            if (!done.tryAcquire(timeoutSeconds, TimeUnit.SECONDS)) {
                throw IllegalStateException("No result after $timeoutSeconds s")
            }
            failure?.let { throw it }
            return found
        }

        private fun cleaned(picture: CameraPicture): Bitmap {
            val width = picture.width
            val height = picture.height
            val target = bitmap?.takeIf { it.width == width && it.height == height }
                ?: createBitmap(width, height).also { bitmap = it }
            val bytes = width * height * 4
            val packed = pixels?.takeIf { it.capacity() == bytes }
                ?: ByteBuffer.allocateDirect(bytes).also { pixels = it }
            grain = NativeCore.clean(picture.bytes, picture.stride, width, height, packed)
            check(grain >= 0f) { "Unexpected picture size" }
            packed.rewind()
            target.copyPixelsFromBuffer(packed)
            return target
        }

        override fun close() = landmarker.close()
    }

    private companion object {
        const val TAG = "Landmarker"
        const val MODEL = "hand_landmarker.task"
        const val FINDER = "hand_detector.tflite"
        const val POINTS = "hand_landmarks_detector.tflite"
        const val COMPACT_POINTS = "hand_points_compact.tflite"
    }
}
