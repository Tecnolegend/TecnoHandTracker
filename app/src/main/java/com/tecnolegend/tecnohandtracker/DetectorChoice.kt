package com.tecnolegend.tecnohandtracker

import com.google.mediapipe.tasks.core.Delegate

/** Where hand detection runs, and with which model. The light one is faster and a bit less exact. */
data class Detector(val delegate: Delegate, val light: Boolean) {
    override fun toString() = if (light) "$delegate light" else "$delegate"

    companion object {
        fun parse(text: String?): Detector? = DetectorChoice.ALL.find { it.toString() == text }
    }
}

/**
 * Finds the detector that suits this phone. The GPU is often the fastest, but on some phones it is
 * far slower than the CPU, above all while it also draws a 120 Hz screen. Only measuring tells.
 * Stops at the first one that keeps up with the camera.
 */
class DetectorChoice(
    saved: Detector? = null,
    private val warmUp: Int = 5,
    private val pictures: Int = 20,
) {
    private val times = FloatArray(pictures)
    private var count = 0
    private val medians = LinkedHashMap<Detector, Float>()
    private val left = ArrayDeque(ALL)

    var current: Detector = saved ?: left.first()
        private set
    var isDone = saved != null
        private set

    /** Takes the time of one picture with a hand. Afterwards [current] may be another one. */
    fun add(ms: Float) {
        if (isDone) return
        // The first ones include loading and compiling.
        if (count >= warmUp) times[count - warmUp] = ms
        if (++count < warmUp + pictures) return
        count = 0
        times.sort()
        val median = times[pictures / 2]
        medians[current] = median
        left.remove(current)
        if (median <= FAST_ENOUGH_MS) isDone = true else next()
    }

    /** [current] cannot be used on this phone. */
    fun failed() {
        val broken = current.delegate
        left.removeAll { it.delegate == broken }
        medians.keys.removeAll { it.delegate == broken }
        count = 0
        isDone = false
        if (left.isEmpty() && medians.isEmpty()) error("Hand detection does not work on this phone")
        next()
    }

    private fun next() {
        left.firstOrNull()?.let {
            current = it
            return
        }
        isDone = true
        val full = medians.filterKeys { !it.light }.minByOrNull { it.value }
        val light = medians.filterKeys { it.light }.minByOrNull { it.value }
        // Exactness is only given up for a gain that can be felt.
        val best = if (full != null && (light == null || light.value > full.value * WORTH_IT)) full else light
        current = checkNotNull(best).key
    }

    companion object {
        val ALL = listOf(
            Detector(Delegate.GPU, light = false),
            Detector(Delegate.CPU, light = false),
            Detector(Delegate.GPU, light = true),
            Detector(Delegate.CPU, light = true),
        )

        /** Leaves time for the rest at 30 pictures per second. */
        private const val FAST_ENOUGH_MS = 26f
        private const val WORTH_IT = 0.85f
    }
}
