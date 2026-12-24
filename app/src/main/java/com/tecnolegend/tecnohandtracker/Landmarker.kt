package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.util.Log
import java.nio.ByteBuffer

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
    private val choice: DetectorChoice = DetectorChoice(),
    /** Called once, when the choice is final. */
    private val onChosen: (Detector) -> Unit = {},
    private val onResult: (found: Boolean, inferenceNs: Long) -> Unit,
) : AutoCloseable {
    private val boost = Boost(context)
    private var boosted = false
    private var finder: Finder? = null

    /** The one in use, or null before the first picture. */
    @Volatile
    var detector: Detector? = null
        private set

    val grain: Float get() = finder?.grain ?: 0f

    /** Loads the model. Slow. */
    private fun prepare(): Finder {
        while (true) {
            finder?.let { return it }
            val wanted = choice.current
            try {
                boost.prepare()
                boosted = false
                finder = Finder(wanted)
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
    private inner class Finder(detector: Detector) : AutoCloseable {
        private val handle =
            NativeCore.createAnalyzer(read(MODEL), if (detector.isExact) null else read(COMPACT_POINTS))

        /** See `grain.rs`. */
        val grain get() = NativeCore.analyzerGrain(handle)

        fun find(picture: CameraPicture) = NativeCore.analyze(
            handle, picture.timeNs, picture.bytes, picture.stride, picture.width, picture.height, picture.rotation, hand,
        )

        override fun close() = NativeCore.destroyAnalyzer(handle)

        private fun read(name: String): ByteBuffer {
            val bytes = context.assets.open(name).use { it.readBytes() }
            return ByteBuffer.allocateDirect(bytes.size).put(bytes)
        }
    }

    private companion object {
        const val TAG = "Landmarker"
        const val MODEL = "hand_landmarker.task"
        const val COMPACT_POINTS = "hand_points_compact.tflite"
    }
}
