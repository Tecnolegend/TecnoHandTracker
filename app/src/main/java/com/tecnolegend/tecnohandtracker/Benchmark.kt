package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Process
import android.os.SystemClock
import android.util.Log
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale
import kotlin.math.abs
import org.json.JSONArray
import org.json.JSONObject

/**
 * Measures this phone: every detector plays all scenes of `rust/bench`, then the best one runs at the
 * pace of the camera while the battery is watched. Saves nothing and does not use the camera.
 */
class Benchmark(
    private val context: Context,
    private val detectors: List<Detector> = Detector.entries,
    private val scenes: IntRange = 0 until NativeBenchmark.scenes(),
    private val batterySeconds: Int = 20,
    /** Any thread. [progress] goes from 0 to 1. */
    private val onReport: (progress: Float, text: String) -> Unit,
) {
    private class Score(val detector: Detector, val json: JSONObject) {
        val ms = json.getDouble("detect_median")
        val total = json.getDouble("score")
    }

    @Volatile private var cancelled = false
    private val hand = direct(Frame.INPUT_FLOATS * 4)
    private val picture = CameraPicture(
        direct(NativeBenchmark.WIDTH * NativeBenchmark.HEIGHT * 4),
        NativeBenchmark.WIDTH * 4,
        NativeBenchmark.WIDTH,
        NativeBenchmark.HEIGHT,
    )
    private var found = false
    private var tookNs = 0L
    private val lines = StringBuilder()
    private var done = 0
    private val steps = detectors.size * scenes.count() + 2

    private val thread = Thread({
        // As the thread of the camera pictures, otherwise it would be measured on the slow cores.
        Process.setThreadPriority(Process.THREAD_PRIORITY_DISPLAY)
        try {
            run()
        } catch (e: RuntimeException) {
            Log.e(TAG, "The benchmark failed", e)
            report("Failed: ${e.message}", 1f)
        }
    }, "benchmark")

    fun start() = thread.start()

    fun cancel() {
        cancelled = true
    }

    /** For tests. */
    fun join() = thread.join()

    private fun run() {
        lines.append("Version ").append(NativeCore.version()).append('\n')
        report("Starting")
        val scores = detectors.mapNotNull { if (cancelled) null else play(it) }
        val best = scores.maxByOrNull { it.total } ?: return report("No detector works", 1f)
        if (cancelled) return
        battery(best.detector)
        if (!cancelled) report("", 1f)
    }

    private fun landmarker(detector: Detector) =
        Landmarker(context, hand, choice = DetectorChoice(detector)) { isThere, ns ->
            found = isThere
            tookNs = ns
        }

    private fun play(detector: Detector): Score? {
        val results = JSONArray()
        landmarker(detector).use { landmarker ->
            for (scene in scenes) {
                report("${detector.label}, test ${scene + 1}")
                val handle = NativeBenchmark.begin(scene)
                // The scenes follow each other with a pause, as if the hand had been away.
                val beginNs = (scene + 1) * 1_000_000_000_000L
                try {
                    var count = 0L
                    while (!cancelled) {
                        val next = NativeBenchmark.next(handle, picture.bytes)
                        if (next == NativeBenchmark.DONE) break
                        picture.timeNs = beginNs + ++count * FRAME_NS
                        if (next != NativeBenchmark.DETECT) continue
                        landmarker.detect(picture)
                        NativeBenchmark.detected(handle, found, tookNs, hand)
                    }
                } finally {
                    results.put(JSONObject(NativeBenchmark.end(handle)))
                }
                done++
                if (cancelled) return null
                if (landmarker.detector != detector) {
                    lines.append("\n${detector.label}: does not work here\n")
                    return null
                }
            }
        }
        val score = Score(detector, JSONObject(NativeBenchmark.summary(results.toString())))
        lines.append('\n').append(describe(score))
        Log.i(TAG, "$detector ${score.json}")
        return score
    }

    private fun describe(score: Score): String {
        val s = score.json
        return String.format(
            Locale.ENGLISH,
            "%s: %.1f of 100\n" +
                "Precision %.0f, steadiness %.0f, usefulness %.0f, reliability %.0f\n" +
                "Targets: %d of %d, %.1f s each, %.2f bits/s\n" +
                "Hard tests: found %.1f %%, exact %.1f %%, on the icon %.1f %%\n" +
                "First tests, to compare with older versions:\n" +
                "Speed: %.1f ms, slowest %.1f ms\n" +
                "Hand found: %.1f %%, exact: %.1f %%\n" +
                "Cursor on the icon: %.1f %%\n" +
                "Jumps: %.0f px, wrong: %d, gestures: %d of %d\n",
            score.detector.label,
            score.total,
            s.getDouble("precision"),
            s.getDouble("steadiness"),
            s.getDouble("usefulness"),
            s.getDouble("reliability"),
            s.getInt("reached"),
            s.getInt("targets"),
            s.getDouble("target_seconds"),
            s.getDouble("throughput"),
            s.getDouble("hard_found"),
            s.getDouble("hard_exact"),
            s.getDouble("hard_control"),
            score.ms,
            s.getDouble("detect_p95"),
            s.getDouble("found"),
            s.getDouble("exact"),
            s.getDouble("control"),
            s.getDouble("jerk"),
            s.getInt("wrong") + s.getInt("false_actions"),
            s.getInt("gestures"),
            s.getInt("all_gestures"),
        )
    }

    /** First at rest with the screen on, then with the detector. The difference is what it costs. */
    private fun battery(detector: Detector) {
        val film = film()
        report("Battery, at rest")
        val rest = watch { SystemClock.sleep(FRAME_NS / 1_000_000) }
        done++
        report("Battery, ${detector.label}")
        var n = 0
        val busy = landmarker(detector).use { landmarker ->
            var due = System.nanoTime()
            watch {
                // To and fro, so the hand never jumps.
                val i = n % (film.size * 2)
                picture.timeNs = ++n * FRAME_NS
                val shown = CameraPicture(
                    film[if (i < film.size) i else film.size * 2 - 1 - i],
                    picture.stride, picture.width, picture.height, 0, picture.timeNs,
                )
                landmarker.detect(shown)
                due = maxOf(due + FRAME_NS, System.nanoTime() - FRAME_NS)
                val wait = (due - System.nanoTime()) / 1_000_000
                if (wait > 0) SystemClock.sleep(wait)
            }
        }
        done++
        lines.append(
            String.format(
                Locale.ENGLISH,
                "\nAt the pace of the camera (%s)\nPictures: %.1f per second\nProcessor: %.0f %% of one core\n",
                detector.label, n / busy.seconds, (busy.cpuSeconds / busy.seconds) * 100,
            ),
        )
        lines.append(
            when {
                isPluggedIn() -> "Battery: unplug the phone to measure it\n"
                rest.milliwatts == null || busy.milliwatts == null -> "Battery: this phone does not tell\n"
                else -> String.format(
                    Locale.ENGLISH,
                    "Battery: %.0f mW at rest, %.0f mW with hand detection, without the camera\n",
                    rest.milliwatts, busy.milliwatts,
                )
            },
        )
        Log.i(TAG, lines.toString())
    }

    /** A few pictures of a waving hand, painted in advance. */
    private fun film(): List<ByteBuffer> {
        val handle = NativeBenchmark.begin(WAVING)
        try {
            return List(FILM) {
                direct(picture.bytes.capacity()).also { NativeBenchmark.next(handle, it) }
            }
        } finally {
            NativeBenchmark.end(handle)
        }
    }

    private class Usage(val seconds: Double, val cpuSeconds: Double, val milliwatts: Double?)

    private fun watch(step: () -> Unit): Usage {
        val manager = context.getSystemService(BatteryManager::class.java)
        val currents = ArrayList<Double>()
        val from = SystemClock.elapsedRealtime()
        val cpu = Process.getElapsedCpuTime()
        val end = from + batterySeconds * 1000L
        var nextLook = from + 1000 // The first second still shows what was before.
        while (!cancelled) {
            val now = SystemClock.elapsedRealtime()
            if (now >= end) break
            if (now >= nextLook) {
                nextLook = now + 250
                val current = manager.getLongProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW)
                if (current != Long.MIN_VALUE && current != 0L) currents += abs(current.toDouble())
            }
            step()
        }
        val seconds = (SystemClock.elapsedRealtime() - from) / 1000.0
        val cpuSeconds = (Process.getElapsedCpuTime() - cpu) / 1000.0
        val volts = battery()?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0)?.takeIf { it > 0 }
        if (currents.isEmpty() || volts == null) return Usage(seconds, cpuSeconds, null)
        val mean = currents.average()
        // Microamperes, but some phones report milliamperes. None runs its screen with 10 mA.
        val milliamperes = if (mean < 10_000) mean else mean / 1000
        // Millivolts, but some phones report volts.
        return Usage(seconds, cpuSeconds, milliamperes * if (volts < 100) volts.toDouble() else volts / 1000.0)
    }

    private fun battery(): Intent? =
        context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))

    private fun isPluggedIn() = (battery()?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0

    private fun report(now: String, progress: Float = done.toFloat() / steps) {
        if (!cancelled) onReport(progress, if (now.isEmpty()) lines.toString() else "$now\n\n$lines")
    }

    private fun direct(bytes: Int) = ByteBuffer.allocateDirect(bytes).order(ByteOrder.nativeOrder())

    private companion object {
        const val TAG = "Benchmark"
        const val FRAME_NS = 33_333_333L

        /** Place in the list of `scene.rs`. */
        const val WAVING = 2
        const val FILM = 30
    }
}
