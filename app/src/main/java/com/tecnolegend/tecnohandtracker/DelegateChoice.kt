package com.tecnolegend.tecnohandtracker

import com.google.mediapipe.tasks.core.Delegate

/**
 * Finds out whether the GPU or the CPU detects hands faster. On many phones it is the GPU, but on
 * others it is far slower, above all while it also draws a 120 Hz screen. Only measuring tells.
 */
class DelegateChoice(private var gpuMs: Float = Float.NaN) {
    private val times = FloatArray(PICTURES)
    private var count = 0

    var isDone = false
        private set

    /** Takes the time of one picture with a hand. Returns the delegate to use from now on. */
    fun add(current: Delegate, ms: Float): Delegate {
        if (isDone) return current
        // The first ones include loading and compiling.
        if (count >= WARM_UP) times[count - WARM_UP] = ms
        if (++count < WARM_UP + PICTURES) return current
        count = 0
        times.sort()
        val median = times[PICTURES / 2]
        if (current == Delegate.GPU) {
            if (gpuMs.isNaN() && median > FAST_MS) {
                gpuMs = median
                return Delegate.CPU
            }
            isDone = true
            return Delegate.GPU
        }
        isDone = true
        return if (median > gpuMs * CLEARLY) Delegate.GPU else Delegate.CPU
    }

    /** The GPU does not work at all. */
    fun onlyCpu() {
        isDone = true
    }

    private companion object {
        const val WARM_UP = 5
        const val PICTURES = 25

        /** Faster than a 60 fps camera: nothing to gain. */
        const val FAST_MS = 16f

        /** The GPU leaves the CPU free for the rest, so it wins if both are about the same. */
        const val CLEARLY = 0.9f
    }
}
