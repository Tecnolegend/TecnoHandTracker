package com.tecnolegend.tecnohandtracker

/** What finds the hand. The first two are our own analyzer in Rust, the others are MediaPipe. */
enum class Detector(val label: String, val isOwn: Boolean, val isExact: Boolean) {
    OWN("Rust", true, true),

    /** Works with 8-bit numbers: faster and a bit less exact. */
    COMPACT("Rust compact", true, false),
    GPU("MediaPipe GPU", false, true),
    CPU("MediaPipe CPU", false, true),
    ;

    companion object {
        fun parse(name: String?): Detector? = entries.find { it.name == name }
    }
}

/**
 * Finds the detector that suits this phone, by measuring. Stops at the first exact one that keeps
 * up with the camera.
 */
class DetectorChoice(
    saved: Detector? = null,
    private val warmUp: Int = 5,
    private val pictures: Int = 20,
) {
    private val times = FloatArray(pictures)
    private var count = 0
    private val medians = LinkedHashMap<Detector, Float>()
    private val left = ArrayDeque(Detector.entries)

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
        if (median <= FAST_ENOUGH_MS && current.isExact) isDone = true else next()
    }

    /** [current] cannot be used on this phone. */
    fun failed() {
        val broken = current
        // If one of our own does not start, neither does the other.
        left.removeAll { it == broken || (broken.isOwn && it.isOwn) }
        medians.keys.removeAll { it == broken || (broken.isOwn && it.isOwn) }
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
        val exact = medians.filterKeys { it.isExact }.minByOrNull { it.value }
        val other = medians.filterKeys { !it.isExact }.minByOrNull { it.value }
        // Exactness is only given up for a gain that can be felt.
        val best = if (exact != null && (other == null || other.value > exact.value * WORTH_IT)) exact else other
        current = checkNotNull(best).key
    }

    companion object {
        /** Leaves time for the rest at 30 pictures per second. */
        private const val FAST_ENOUGH_MS = 20f
        private const val WORTH_IT = 0.75f
    }
}
