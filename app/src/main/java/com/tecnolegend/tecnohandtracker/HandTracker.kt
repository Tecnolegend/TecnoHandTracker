package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Bitmap
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.util.Range
import android.util.Size
import androidx.annotation.OptIn
import androidx.camera.camera2.interop.Camera2CameraInfo
import androidx.camera.camera2.interop.Camera2Interop
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import androidx.core.graphics.createBitmap
import androidx.lifecycle.LifecycleOwner
import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarkerResult
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.util.concurrent.Executors

/**
 * Front camera to cursor: CameraX frame, MediaPipe landmarks, Rust engine.
 *
 * Two threads share the work. The camera thread follows the fingertip in every picture, which takes
 * about a millisecond, and moves the cursor at once. The detector thread finds the whole hand in the
 * newest picture whenever it is free; that is slower, reads the gestures and corrects the cursor.
 * Public functions are for the main thread.
 */
class HandTracker(
    private val context: Context,
    private val owner: LifecycleOwner,
    settings: SettingsStore,
    private val listener: Listener,
) {
    interface Listener {
        /** Runs on a background thread. [frame] is laid out as in [Frame] and reused. */
        fun onFrame(frame: FloatBuffer, sensorNs: Long)

        /** Main thread. */
        fun onCameraReady()

        /** Any thread. */
        fun onCameraError(message: String)
    }

    val stats = Stats()
    val detectorName: String get() = landmarker.detector?.toString() ?: "-"

    private val inputBytes = directBuffer(Frame.INPUT_FLOATS)
    private val outputBytes = directBuffer(Frame.OUTPUT_FLOATS)
    private val input = inputBytes.asFloatBuffer()
    private val output = outputBytes.asFloatBuffer()
    private val targetBytes = directBuffer(AimScanner.MAX_TARGETS * 4)
    private val targets = targetBytes.asFloatBuffer()
    private val engine = NativeCore.create(inputBytes, outputBytes, settings.json)

    private val executor = Executors.newSingleThreadExecutor { work ->
        Thread({
            Process.setThreadPriority(Process.THREAD_PRIORITY_DISPLAY)
            work.run()
        }, "camera-frames")
    }
    private val detectors = context.getSharedPreferences("detector", Context.MODE_PRIVATE)
    private val landmarker = Landmarker(
        context,
        // Measured again after every update.
        choice = DetectorChoice(Detector.parse(detectors.getString(NativeCore.version(), null))),
        onChosen = { detectors.edit { clear().putString(NativeCore.version(), it.toString()) } },
        onResult = ::onLandmarks,
    )

    /** In poor light the camera itself slows down, whatever rate it was asked for. */
    private val cameraClock = object : CameraCaptureSession.CaptureCallback() {
        override fun onCaptureStarted(
            session: CameraCaptureSession,
            request: CaptureRequest,
            timestamp: Long,
            frameNumber: Long,
        ) = stats.camera(timestamp)
    }

    private var provider: ProcessCameraProvider? = null
    private var analysis: ImageAnalysis? = null
    private var wanted = false
    private var closed = false
    private var displayRotation = 0

    /** A camera picture as it came, waiting for the detector or in its hands. */
    private class Picture {
        var bytes: ByteBuffer? = null
        var stride = 0
        var width = 0
        var height = 0
        var rotation = 0
        var timeNs = 0L

        fun fill(image: ImageProxy, timeNs: Long) {
            val plane = image.planes[0]
            val from = plane.buffer
            from.rewind()
            val to = bytes?.takeIf { it.capacity() >= from.remaining() }
                ?: ByteBuffer.allocateDirect(from.remaining()).also { bytes = it }
            to.clear()
            to.put(from)
            stride = plane.rowStride
            width = image.width
            height = image.height
            rotation = image.imageInfo.rotationDegrees
            this.timeNs = timeNs
        }
    }

    private val detecting = Executors.newSingleThreadExecutor { work ->
        Thread({
            // MediaPipe's threads inherit this. The cursor no longer waits for them, and drawing
            // the screen must not wait for them either.
            Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
            work.run()
        }, "hand-detector")
    }
    private val detection = Runnable(::detectWaiting)

    /** Guards the next three. */
    private val handover = Any()
    private var waiting = Picture()
    private var isWaiting = false
    private var isDetecting = false

    // Detector thread.
    private var working = Picture()
    private var bitmap: Bitmap? = null
    private var pixels: ByteBuffer? = null

    // Camera thread.
    private var lastRunNs = 0L

    @Volatile private var lastHandNs = 0L

    /** Guards the output buffer until everyone has read it. */
    private val delivery = Any()
    private var followedNs = 0L

    @Volatile private var batterySaver = settings.values.batterySaver
    @Volatile private var paused = false

    /** Added to camera timestamps to get [SystemClock.elapsedRealtimeNanos]. */
    @Volatile private var clockOffsetNs = 0L

    fun configure(settings: SettingsStore) {
        batterySaver = settings.values.batterySaver
        NativeCore.configure(engine, settings.json)
    }

    fun setScreen(width: Int, height: Int, rotation: Int) {
        NativeCore.setScreen(engine, width.toFloat(), height.toFloat())
        displayRotation = rotation
        analysis?.targetRotation = rotation
    }

    /** See [NativeCore.setTargets]. */
    fun setTargets(edges: FloatArray) {
        if (closed) return
        targets.clear()
        targets.put(edges)
        NativeCore.setTargets(engine, targetBytes, edges.size / 4)
    }

    /** See [NativeCore.setHolds]. */
    fun setHolds(on: Boolean) {
        if (!closed) NativeCore.setHolds(engine, on)
    }

    /** Returns the event that ends a touch in progress. */
    fun setPaused(paused: Boolean): Int = NativeCore.setPaused(engine, paused)

    fun start() {
        wanted = true
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (!wanted || closed) return@addListener
            try {
                bind(future.get())
                listener.onCameraReady()
            } catch (e: Exception) { // Camera missing, blocked by policy, or in use.
                Log.e(TAG, "The front camera could not be opened", e)
                listener.onCameraError(e.cause?.message ?: e.message ?: "Unknown camera error")
            }
        }, ContextCompat.getMainExecutor(context))
    }

    /** Turns the camera off. The model stays loaded, so [start] is quick. */
    fun stop() {
        wanted = false
        analysis?.let { provider?.unbind(it) }
        analysis = null
        stats.clear()
    }

    fun close() {
        if (closed) return
        closed = true
        stop()
        // After the last frame on both threads, because that frame may still be running.
        executor.execute {
            detecting.execute {
                landmarker.close()
                NativeCore.destroy(engine)
            }
            detecting.shutdown()
        }
        executor.shutdown()
    }

    @OptIn(ExperimentalCamera2Interop::class)
    private fun bind(provider: ProcessCameraProvider) {
        this.provider = provider
        analysis?.let(provider::unbind)
        val selector = CameraSelector.DEFAULT_FRONT_CAMERA
        val camera = Camera2CameraInfo.from(provider.getCameraInfo(selector))

        val realtime = camera.getCameraCharacteristic(CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE) ==
            CameraMetadata.SENSOR_INFO_TIMESTAMP_SOURCE_REALTIME
        // Without that guarantee cameras use the clock that stops during deep sleep.
        clockOffsetNs = if (realtime) 0L else SystemClock.elapsedRealtimeNanos() - System.nanoTime()

        val resolution = ResolutionSelector.Builder()
            .setResolutionStrategy(
                ResolutionStrategy(
                    Size(640, 480),
                    ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
                ),
            )
            .build()
        val builder = ImageAnalysis.Builder()
            .setResolutionSelector(resolution)
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
            .setTargetRotation(displayRotation)
        val ranges = camera.getCameraCharacteristic(
            CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES,
        )
        val extender = Camera2Interop.Extender(builder)
        pickFrameRate(ranges.orEmpty())?.let {
            extender.setCaptureRequestOption(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, it)
        }
        extender.setSessionCaptureCallback(cameraClock)
        val useCase = builder.build()
        useCase.setAnalyzer(executor, ::analyze)
        provider.bindToLifecycle(owner, selector, useCase)
        analysis = useCase
    }

    private fun analyze(image: ImageProxy) {
        try {
            image.use {
                if (closed) return
                val timeNs = it.imageInfo.timestamp + clockOffsetNs
                follow(it, timeNs)
                if (isDue()) handOver(it, timeNs)
            }
        } catch (e: RuntimeException) {
            fail(e)
        }
    }

    private fun fail(e: RuntimeException) {
        Log.e(TAG, "Hand detection failed", e)
        listener.onCameraError(e.message ?: "Hand detection failed")
    }

    private fun follow(image: ImageProxy, timeNs: Long) {
        val plane = image.planes[0]
        val turn = image.imageInfo.rotationDegrees
        synchronized(delivery) {
            followedNs = timeNs
            if (NativeCore.follow(engine, timeNs, plane.buffer, plane.rowStride, image.width, image.height, turn)) {
                stats.cursor(timeNs)
                listener.onFrame(output, timeNs)
            }
        }
    }

    /** Gives the picture to the detector. One that is still waiting there is out of date. */
    private fun handOver(image: ImageProxy, timeNs: Long) {
        synchronized(handover) {
            waiting.fill(image, timeNs)
            isWaiting = true
            if (isDetecting) return
            isDetecting = true
        }
        detecting.execute(detection)
    }

    private fun detectWaiting() {
        while (true) {
            synchronized(handover) {
                if (!isWaiting || closed) {
                    isDetecting = false
                    return
                }
                isWaiting = false
                working = waiting.also { waiting = working }
            }
            try {
                landmarker.detect(cleaned(working), working.rotation)
            } catch (e: RuntimeException) {
                fail(e)
            }
        }
    }

    /** Skips frames to save power when full speed has no use. */
    private fun isDue(): Boolean {
        val now = System.nanoTime()
        val idle = now - lastHandNs > IDLE_AFTER_NS
        val interval = when {
            idle -> IDLE_INTERVAL_NS
            // Often enough to follow the gesture that resumes.
            paused -> PAUSED_INTERVAL_NS
            batterySaver -> SAVER_INTERVAL_NS
            else -> 0L
        }
        if (now - lastRunNs < interval) return false
        lastRunNs = now
        return true
    }

    private fun cleaned(picture: Picture): Bitmap {
        val width = picture.width
        val height = picture.height
        val target = bitmap?.takeIf { it.width == width && it.height == height }
            ?: createBitmap(width, height).also { bitmap = it }
        val bytes = width * height * 4
        val packed = pixels?.takeIf { it.capacity() == bytes }
            ?: ByteBuffer.allocateDirect(bytes).also { pixels = it }
        val grain = NativeCore.clean(checkNotNull(picture.bytes), picture.stride, width, height, packed)
        check(grain >= 0f) { "Unexpected picture size" }
        stats.grain = grain
        packed.rewind()
        target.copyPixelsFromBuffer(packed)
        return target
    }

    private fun onLandmarks(result: HandLandmarkerResult?, inferenceNs: Long) {
        val picture = working
        stats.frame(picture.timeNs, inferenceNs)
        synchronized(delivery) {
            if (result != null) {
                lastHandNs = System.nanoTime()
                Frame.putHand(input, result)
            }
            val isAhead = NativeCore.process(
                engine, result != null, picture.timeNs, picture.width, picture.height, picture.rotation,
            )
            paused = output.get(Frame.PAUSED) != 0f
            val timeNs = if (isAhead) followedNs else picture.timeNs
            if (result != null) stats.cursor(timeNs)
            listener.onFrame(output, timeNs)
        }
    }

    companion object {
        private const val TAG = "HandTracker"
        private const val IDLE_AFTER_NS = 10_000_000_000L
        private const val IDLE_INTERVAL_NS = 120_000_000L
        private const val PAUSED_INTERVAL_NS = 45_000_000L
        private const val SAVER_INTERVAL_NS = 62_000_000L

        private fun directBuffer(floats: Int): ByteBuffer =
            ByteBuffer.allocateDirect(floats * Float.SIZE_BYTES).order(ByteOrder.nativeOrder())

        /**
         * Highest rate up to 60 fps. Between ranges with the same top, prefers the one that may
         * drop lowest but not under 30, which keeps the image bright enough indoors.
         */
        fun pickFrameRate(ranges: Array<out Range<Int>>): Range<Int>? {
            val top = ranges.filter { it.upper <= 60 }.maxOfOrNull { it.upper } ?: return null
            val best = ranges.filter { it.upper == top }
            return best.filter { it.lower >= minOf(30, top) }.minByOrNull { it.lower }
                ?: best.maxByOrNull { it.lower }
        }
    }
}
