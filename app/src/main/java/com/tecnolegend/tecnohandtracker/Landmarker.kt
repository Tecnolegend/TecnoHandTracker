package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Log
import com.google.mediapipe.framework.image.BitmapImageBuilder
import com.google.mediapipe.tasks.core.BaseOptions
import com.google.mediapipe.tasks.core.Delegate
import com.google.mediapipe.tasks.vision.core.ImageProcessingOptions
import com.google.mediapipe.tasks.vision.core.RunningMode
import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarker
import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarkerResult
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit

/**
 * MediaPipe hand detection. One frame at a time: [detect] blocks until its result has been handled,
 * so the camera drops the frames in between and the next one is always the newest.
 *
 * [onResult] gets the hand, or null, and the time detection took in nanoseconds. It runs on a
 * MediaPipe thread.
 */
class Landmarker(
    private val context: Context,
    /** Only for a stuck graph. The first run is slow while the GPU compiles the model. */
    private val timeoutSeconds: Long = 20,
    private val choice: DelegateChoice = DelegateChoice(),
    private val onResult: (result: HandLandmarkerResult?, inferenceNs: Long) -> Unit,
) : AutoCloseable {
    private var landmarker: HandLandmarker? = null
    private val done = Semaphore(0)
    private val rotations = HashMap<Int, ImageProcessingOptions>()
    private var lastTimestamp = 0L

    @Volatile private var lastHandMs = 0f

    @Volatile private var startedNs = 0L
    @Volatile private var failure: RuntimeException? = null

    /** The delegate in use, or null before the first frame. */
    @Volatile
    var delegate: Delegate? = null
        private set

    /** Creates the model. Slow, especially on the GPU. */
    fun prepare(preferred: Delegate = Delegate.GPU) {
        if (landmarker != null) return
        if (preferred == Delegate.GPU) {
            try {
                create(Delegate.GPU)
                return
            } catch (e: RuntimeException) {
                Log.w(TAG, "No GPU support, using the CPU", e)
                choice.onlyCpu()
            }
        }
        create(Delegate.CPU)
    }

    /** [rotation] is the clockwise turn that makes [bitmap] upright. */
    fun detect(bitmap: Bitmap, rotation: Int) {
        prepare()
        try {
            run(bitmap, rotation)
        } catch (e: RuntimeException) {
            if (delegate != Delegate.GPU) throw e
            Log.w(TAG, "GPU detection failed, switching to the CPU", e)
            choice.onlyCpu()
            close()
            create(Delegate.CPU)
            run(bitmap, rotation)
        }
        chooseFaster()
    }

    private fun chooseFaster() {
        val current = delegate ?: return
        val ms = lastHandMs
        if (choice.isDone || ms == 0f) return
        lastHandMs = 0f
        val next = choice.add(current, ms)
        if (next == current) return
        Log.i(TAG, "Switching from $current to $next, the last picture took $ms ms")
        close()
        prepare(next)
    }

    private fun run(bitmap: Bitmap, rotation: Int) {
        val options = rotations.getOrPut(rotation) {
            ImageProcessingOptions.builder().setRotationDegrees(rotation).build()
        }
        // MediaPipe needs strictly increasing timestamps.
        lastTimestamp = maxOf(lastTimestamp + 1, SystemClock.uptimeMillis())
        done.drainPermits()
        failure = null
        startedNs = System.nanoTime()
        checkNotNull(landmarker).detectAsync(BitmapImageBuilder(bitmap).build(), options, lastTimestamp)
        if (!done.tryAcquire(timeoutSeconds, TimeUnit.SECONDS)) {
            throw IllegalStateException("No result after $timeoutSeconds s")
        }
        failure?.let { throw it }
    }

    private fun create(delegate: Delegate) {
        val base = BaseOptions.builder()
            .setModelAssetPath(MODEL)
            .setDelegate(delegate)
            .build()
        val options = HandLandmarker.HandLandmarkerOptions.builder()
            .setBaseOptions(base)
            .setRunningMode(RunningMode.LIVE_STREAM)
            .setNumHands(1)
            .setResultListener { result, _ ->
                val elapsed = System.nanoTime() - startedNs
                if (result.landmarks().isNotEmpty()) lastHandMs = elapsed / 1e6f
                try {
                    onResult(result.takeIf { it.landmarks().isNotEmpty() }, elapsed)
                } catch (e: RuntimeException) {
                    failure = e
                } finally {
                    done.release()
                }
            }
            .setErrorListener {
                failure = it
                done.release()
            }
            .build()
        landmarker = HandLandmarker.createFromOptions(context, options)
        this.delegate = delegate
    }

    override fun close() {
        try {
            landmarker?.close()
        } catch (e: RuntimeException) {
            Log.w(TAG, "Closing the landmarker failed", e)
        }
        landmarker = null
        delegate = null
    }

    private companion object {
        const val TAG = "Landmarker"
        const val MODEL = "hand_landmarker.task"
    }
}
