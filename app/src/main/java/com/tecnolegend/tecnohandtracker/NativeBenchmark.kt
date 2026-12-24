package com.tecnolegend.tecnohandtracker

import java.nio.ByteBuffer

/** Painted scenes with a moving hand, and the exact truth about them. See `rust/bench`. */
object NativeBenchmark {
    const val WIDTH = 480
    const val HEIGHT = 640

    /** Answers of [next]: find the hand and call [detected], nothing to do yet, the scene is over. */
    const val DETECT = 0
    const val DONE = 2

    init {
        System.loadLibrary("tht_core")
    }

    @JvmStatic external fun scenes(): Int

    @JvmStatic external fun begin(scene: Int): Long

    /** Copies the next RGBA picture to [picture]. */
    @JvmStatic external fun next(handle: Long, picture: ByteBuffer): Int

    /** [hand] is laid out as the input in [Frame]. */
    @JvmStatic external fun detected(handle: Long, found: Boolean, tookNs: Long, hand: ByteBuffer)

    /** The result as JSON. The handle is gone afterwards. */
    @JvmStatic external fun end(handle: Long): String

    /** From a JSON array of results. */
    @JvmStatic external fun summary(results: String): String
}
