package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.os.Build
import android.os.PerformanceHintManager
import android.util.Log
import androidx.annotation.RequiresApi
import java.io.File

/**
 * Tells Android 12 and later which threads detect hands and how long that may take. Otherwise the
 * processor slows down between two pictures and needs a while to get going again, every time.
 */
class Boost(private val context: Context) {
    private var before: Set<Int> = emptySet()
    private var session: AutoCloseable? = null

    /** Call before the detector starts its threads. */
    fun prepare() {
        close()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) before = threads()
    }

    /** Call when they are running, from the thread that waits for them. */
    fun start() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) session = open()
    }

    /** One picture took this long. */
    fun report(ns: Long) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && ns > 0) {
            (session as? PerformanceHintManager.Session)?.reportActualWorkDuration(ns)
        }
    }

    fun close() {
        session?.close()
        session = null
    }

    @RequiresApi(Build.VERSION_CODES.S)
    private fun open(): AutoCloseable? = try {
        val ids = threads() - before + android.os.Process.myTid()
        context.getSystemService(PerformanceHintManager::class.java)
            ?.createHintSession(ids.toIntArray(), TARGET_NS)
            .also { Log.i(TAG, "${ids.size} threads, ${if (it == null) "not supported" else "on"}") }
    } catch (e: RuntimeException) { // A thread may have ended meanwhile.
        Log.w(TAG, "No performance hints", e)
        null
    }

    private fun threads(): Set<Int> =
        File("/proc/self/task").list().orEmpty().mapNotNullTo(HashSet()) { it.toIntOrNull() }

    private companion object {
        const val TAG = "Boost"

        /** Half the time between two pictures of the camera. */
        const val TARGET_NS = 16_000_000L
    }
}
