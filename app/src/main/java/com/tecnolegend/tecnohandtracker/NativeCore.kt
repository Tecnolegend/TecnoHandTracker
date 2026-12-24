package com.tecnolegend.tecnohandtracker

import java.nio.ByteBuffer

/** Rust tracking core. Only used in the main process. */
object NativeCore {
    init {
        System.loadLibrary("tht_core")
    }

    @JvmStatic external fun version(): String

    /** Returns valid settings, whatever was passed in. */
    @JvmStatic external fun sanitizeSettings(json: String): String

    /** The buffers must stay reachable until [destroy]. */
    @JvmStatic external fun create(input: ByteBuffer, output: ByteBuffer, settings: String): Long

    @JvmStatic external fun destroy(handle: Long)

    @JvmStatic external fun configure(handle: Long, settings: String)

    @JvmStatic external fun setScreen(handle: Long, width: Float, height: Float)

    /** Left, top, right and bottom of each target, 0 to 1. Holds [AimScanner.MAX_TARGETS]. */
    @JvmStatic external fun setTargets(handle: Long, targets: ByteBuffer, count: Int)

    /**
     * Follows the fingertip in a new RGBA picture, without waiting for [process]. Returns true if
     * that moved something; the output buffer then holds the result.
     */
    @JvmStatic
    external fun follow(
        handle: Long, timeNs: Long, picture: ByteBuffer, stride: Int, width: Int, height: Int, rotation: Int,
    ): Boolean

    /**
     * Copies an RGBA picture without padding, and without the grain that dim light causes. Returns
     * how much grain it had, or -1 if a buffer is too small.
     */
    @JvmStatic
    external fun clean(from: ByteBuffer, stride: Int, width: Int, height: Int, to: ByteBuffer): Float

    /**
     * Starts the hand analyzer with the models in MediaPipe's file. [points] may replace the one that
     * marks the points. From then on the calling thread belongs to it and
     * runs on the fast cores; no other may use the handle.
     */
    @JvmStatic external fun createAnalyzer(models: ByteBuffer, points: ByteBuffer?): Long

    @JvmStatic external fun destroyAnalyzer(handle: Long)

    /** Looks for a hand and writes it to [to], laid out like the input of [create]. */
    @JvmStatic
    external fun analyze(
        handle: Long,
        timeNs: Long,
        picture: ByteBuffer,
        stride: Int,
        width: Int,
        height: Int,
        rotation: Int,
        to: ByteBuffer,
    ): Boolean

    /** Like the result of [clean], for the last picture analyzed. */
    @JvmStatic external fun analyzerGrain(handle: Long): Float

    /** Off, a shape that is held means nothing. */
    @JvmStatic external fun setHolds(handle: Long, on: Boolean)

    /** Returns the [Frame] event that ends a touch in progress, or [Frame.NONE]. */
    @JvmStatic external fun setPaused(handle: Long, paused: Boolean): Int

    /** Returns true if the position is already that of the newest picture given to [follow]. */
    @JvmStatic
    external fun process(
        handle: Long,
        hasHand: Boolean,
        timeNs: Long,
        width: Int,
        height: Int,
        rotation: Int,
    ): Boolean
}
