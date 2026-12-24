package com.tecnolegend.tecnohandtracker

/** Rolling measurements for the debug HUD. Thread-safe; recording allocates nothing. */
class Stats {
    private class Series {
        val values = FloatArray(WINDOW)
        var count = 0
        var next = 0

        fun add(value: Float) {
            values[next] = value
            next = (next + 1) % WINDOW
            if (count < WINDOW) count++
        }

        fun clear() {
            count = 0
            next = 0
        }

        fun percentile(sorted: FloatArray, p: Int): Float {
            if (count == 0) return Float.NaN
            values.copyInto(sorted, 0, 0, count)
            sorted.sort(0, count)
            return sorted[(count - 1) * p / 100]
        }
    }

    data class Summary(
        val fps: Float,
        val cursorFps: Float,
        val cameraFps: Float,
        val inferenceMedian: Float,
        val inferenceP95: Float,
        val totalMedian: Float,
        val totalP95: Float,
    )

    /** See [NativeCore.clean]. */
    @Volatile var grain = 0f

    private val interval = Series()
    private val inference = Series()
    private val total = Series()
    private val scratch = FloatArray(WINDOW)
    private var lastFrame = 0L
    private val cursorInterval = Series()
    private var lastCursor = 0L
    private val cameraInterval = Series()
    private var lastCamera = 0L

    /** [sensorNs] is the camera timestamp of a processed frame. */
    @Synchronized
    fun frame(sensorNs: Long, inferenceNs: Long) {
        val gap = (sensorNs - lastFrame) / 1e6f
        if (lastFrame != 0L && gap in 0f..MAX_GAP_MS) interval.add(gap)
        lastFrame = sensorNs
        inference.add(inferenceNs / 1e6f)
    }

    /** The cursor got a position from the picture taken then. */
    @Synchronized
    fun cursor(sensorNs: Long) {
        val gap = (sensorNs - lastCursor) / 1e6f
        if (gap <= 0f) return // A late correction.
        if (lastCursor != 0L && gap <= MAX_GAP_MS) cursorInterval.add(gap)
        lastCursor = sensorNs
    }

    /** The camera took a picture, processed or not. */
    @Synchronized
    fun camera(sensorNs: Long) {
        val gap = (sensorNs - lastCamera) / 1e6f
        if (lastCamera != 0L && gap in 0f..MAX_GAP_MS) cameraInterval.add(gap)
        lastCamera = sensorNs
    }

    /** Time from the camera sensor to the frame that shows the cursor. */
    @Synchronized
    fun shown(totalNs: Long) = total.add(totalNs / 1e6f)

    @Synchronized
    fun clear() {
        interval.clear()
        inference.clear()
        total.clear()
        lastFrame = 0L
        cursorInterval.clear()
        lastCursor = 0L
        cameraInterval.clear()
        lastCamera = 0L
    }

    @Synchronized
    fun summary(): Summary {
        var sum = 0f
        for (i in 0 until interval.count) sum += interval.values[i]
        return Summary(
            fps = if (sum > 0) interval.count * 1000f / sum else 0f,
            cursorFps = 1000f / cursorInterval.percentile(scratch, 50),
            cameraFps = 1000f / cameraInterval.percentile(scratch, 50),
            inferenceMedian = inference.percentile(scratch, 50),
            inferenceP95 = inference.percentile(scratch, 95),
            totalMedian = total.percentile(scratch, 50),
            totalP95 = total.percentile(scratch, 95),
        )
    }

    private companion object {
        /** About four seconds. */
        const val WINDOW = 120
        const val MAX_GAP_MS = 2000f
    }
}
