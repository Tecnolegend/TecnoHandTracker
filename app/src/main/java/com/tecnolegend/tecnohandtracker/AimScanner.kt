package com.tecnolegend.tecnohandtracker

import android.accessibilityservice.AccessibilityService
import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.accessibility.AccessibilityNodeInfo

/**
 * Finds out where the buttons and icons of the app in front are, for auto aim. Uses only their
 * position, size and whether they can be tapped. Never add anything here that uses texts or
 * descriptions: positions and nothing else.
 *
 * Runs on its own thread, because a slow app answers slowly. [request] and [close] are for the main
 * thread, and [onTargets] is called there with left, top, right and bottom of each target, 0 to 1.
 */
class AimScanner(
    private val service: AccessibilityService,
    private val main: Handler,
    private val onTargets: (FloatArray) -> Unit,
) {
    private val thread = HandlerThread("aim-scanner").apply { start() }
    private val worker = Handler(thread.looper)
    private var waiting = false
    private var closed = false
    private var lastScanAt = 0L

    private val bounds = Rect()
    private val found = FloatArray(MAX_TARGETS * 4)

    /** Uptime of the newest request that was accepted. */
    var requestedAt = 0L
        private set

    /** Milliseconds of the last scan. */
    @Volatile var lastScanMs = 0L
        private set

    /** Several requests in a row become one scan. */
    fun request(width: Float, height: Float) {
        if (waiting || closed) return
        waiting = true
        val now = SystemClock.uptimeMillis()
        requestedAt = now
        val delay = (lastScanAt + maxOf(PAUSE_MS, 5 * lastScanMs) - now).coerceAtLeast(CALM_MS)
        worker.postDelayed({
            val started = SystemClock.uptimeMillis()
            val edges = scan(width, height)
            lastScanMs = SystemClock.uptimeMillis() - started
            main.post {
                waiting = false
                lastScanAt = SystemClock.uptimeMillis()
                if (!closed) onTargets(edges)
            }
        }, delay)
    }

    fun close() {
        closed = true
        thread.quit()
    }

    private fun scan(width: Float, height: Float): FloatArray {
        val root = (if (Build.VERSION.SDK_INT >= 33) {
            service.getRootInActiveWindow(AccessibilityNodeInfo.FLAG_PREFETCH_DESCENDANTS_HYBRID)
        } else {
            service.rootInActiveWindow
        }) ?: return FloatArray(0)
        val deadline = SystemClock.uptimeMillis() + LONGEST_MS
        val queue = ArrayDeque<AccessibilityNodeInfo>()
        queue += root
        var count = 0
        var visited = 0
        while (queue.isNotEmpty() && count < MAX_TARGETS && visited < MAX_NODES) {
            if (closed || SystemClock.uptimeMillis() > deadline) break
            val node = queue.removeFirst()
            visited++
            if (!node.isVisibleToUser) continue
            if (node.isEnabled && (node.isClickable || node.isLongClickable || node.isCheckable)) {
                node.getBoundsInScreen(bounds)
                if (!bounds.isEmpty) {
                    found[count * 4] = bounds.left / width
                    found[count * 4 + 1] = bounds.top / height
                    found[count * 4 + 2] = bounds.right / width
                    found[count * 4 + 3] = bounds.bottom / height
                    count++
                }
            }
            for (i in 0 until node.childCount) node.getChild(i)?.let(queue::add)
        }
        return found.copyOf(count * 4)
    }

    companion object {
        /** Must match `aim.rs`. */
        const val MAX_TARGETS = 256
        private const val MAX_NODES = 1500
        private const val LONGEST_MS = 400L

        /** Lets a change on the screen finish first. */
        private const val CALM_MS = 40L

        /** Between two scans. Longer for apps that answer slowly, so at most a sixth of the time goes into it. */
        private const val PAUSE_MS = 150L
    }
}
