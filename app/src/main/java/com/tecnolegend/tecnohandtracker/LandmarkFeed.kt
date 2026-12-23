package com.tecnolegend.tecnohandtracker

import android.os.RemoteException
import java.nio.FloatBuffer

/**
 * Sends live frames to the guide and calibration screens. While one of them is open, gestures are
 * practice and must not control the phone.
 */
object LandmarkFeed {
    @Volatile
    var target: ICoreListener? = null

    val isPractice: Boolean get() = target != null

    private val copy = FloatArray(Frame.OUTPUT_FLOATS)

    /** Camera result thread. */
    fun onFrame(frame: FloatBuffer) {
        val listener = target ?: return
        for (i in copy.indices) copy[i] = frame.get(i)
        try {
            listener.onFrame(copy)
        } catch (_: RemoteException) {
            target = null // The screens were closed.
        }
    }
}
