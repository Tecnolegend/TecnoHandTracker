package com.tecnolegend.tecnohandtracker

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.accessibilityservice.GestureDescription.StrokeDescription
import android.graphics.Path
import android.os.Handler
import android.os.SystemClock
import android.util.Log

/**
 * One virtual finger. A press or drag is a chain of short strokes, each continuing the last, so the
 * finger follows the hand live. While a stroke plays, only the newest target is kept.
 * Main thread only.
 */
class TouchInjector(
    private val service: AccessibilityService,
    private val main: Handler,
    private val onInterrupted: () -> Unit,
) {
    private var stroke: StrokeDescription? = null
    private var playing = false
    private var ending = false
    private var x = 0f
    private var y = 0f
    private var targetX = 0f
    private var targetY = 0f
    private var movedAt = 0L
    private var moveMs = SEGMENT_MS
    private var flingX = 0f
    private var flingY = 0f

    /**
     * If Android never answers, the finger would stay down forever. The limit is generous, because
     * a phone that is only busy must not cut off a long press.
     */
    private val stalled = Runnable {
        Log.w(TAG, "No answer to a touch, lifting the finger")
        cancel()
    }

    private val lift = Runnable(::up)

    /** A page is being moved: the finger rests at the end before it lifts. */
    private var page = false

    val isDown: Boolean get() = stroke != null

    private val chain = object : AccessibilityService.GestureResultCallback() {
        override fun onCompleted(gesture: GestureDescription) {
            main.removeCallbacks(stalled)
            playing = false
            advance()
        }

        override fun onCancelled(gesture: GestureDescription) = interrupted()
    }

    private val tapResult = object : AccessibilityService.GestureResultCallback() {
        override fun onCancelled(gesture: GestureDescription) = onInterrupted()
    }

    fun tap(tapX: Float, tapY: Float) {
        if (isDown) return
        val stroke = StrokeDescription(line(tapX, tapY, tapX, tapY), 0, TAP_MS)
        service.dispatchGesture(gesture(stroke), tapResult, main)
    }

    /** One whole swipe. If it [rolls], the finger leaves while moving, which turns pages. */
    fun swipe(fromX: Float, fromY: Float, toX: Float, toY: Float, rolls: Boolean) {
        if (isDown) return
        if (rolls) {
            val stroke = StrokeDescription(line(fromX, fromY, toX, toY), 0, TURN_MS)
            service.dispatchGesture(gesture(stroke), tapResult, main)
            return
        }
        down(fromX, fromY)
        targetX = toX
        targetY = toY
        moveMs = PAGE_MS
        page = true
    }

    fun down(downX: Float, downY: Float) {
        if (isDown) return
        setPosition(downX, downY)
        targetX = x
        targetY = y
        ending = false
        page = false
        flingX = 0f
        flingY = 0f
        play(StrokeDescription(line(x, y, x, y), 0, SEGMENT_MS, true))
    }

    fun move(newX: Float, newY: Float) {
        if (!isDown || ending) return
        targetX = newX.coerceAtLeast(0f)
        targetY = newY.coerceAtLeast(0f)
        // Fills the time until the next camera picture, or content would move in short jerks.
        val now = SystemClock.uptimeMillis()
        moveMs = (now - movedAt).coerceIn(SEGMENT_MS, LONGEST_SEGMENT_MS)
        movedAt = now
        if (!playing) advance()
    }

    /** Speed in pixels per second that the next [up] leaves the screen with. */
    fun fling(speedX: Float, speedY: Float) {
        flingX = speedX
        flingY = speedY
    }

    fun up() {
        if (!isDown || ending) return
        ending = true
        if (!playing) advance()
    }

    /**
     * Ends the press without clicking. Android has no call for this, but it cancels a touch when a
     * different gesture starts. That gesture is a tap outside the screen, where nothing can react.
     */
    fun cancel() {
        if (!isDown) return
        finish(StrokeDescription(line(OFF_SCREEN, OFF_SCREEN, OFF_SCREEN, OFF_SCREEN), 0, 1))
    }

    private fun advance() {
        val last = stroke ?: return
        val path = line(x, y, targetX, targetY)
        if (ending && (flingX != 0f || flingY != 0f)) {
            // Apps measure the speed at the end, so the finger has to leave while moving.
            val seconds = FLING_MS / 1000f
            // Starts from what is already sent, so movement that is still waiting is not lost.
            val end = line(x, y, targetX + flingX * seconds, targetY + flingY * seconds)
            finish(last.continueStroke(end, 0, FLING_MS, false))
        } else if (ending) {
            finish(last.continueStroke(path, 0, SEGMENT_MS, false))
        } else if (targetX != x || targetY != y) {
            setPosition(targetX, targetY)
            play(last.continueStroke(path, 0, moveMs, true))
        } else if (page) {
            // Takes the momentum out. Starts when the way is done, however slow the phone is.
            // Only waits: Android refuses a stroke in which nothing changes, and forgets the finger.
            page = false
            main.postDelayed(lift, REST_MS)
        } // Otherwise it stays down until something changes.
    }

    private fun play(next: StrokeDescription) {
        stroke = next
        playing = true
        main.postDelayed(stalled, STALLED_MS)
        if (!service.dispatchGesture(gesture(next), chain, main)) interrupted()
    }

    private fun finish(last: StrokeDescription) {
        main.removeCallbacks(stalled)
        main.removeCallbacks(lift)
        stroke = null
        playing = false
        ending = false
        if (!service.dispatchGesture(gesture(last), null, main)) Log.w(TAG, "Lifting the finger was refused")
    }

    /** A real touch, or the system, took over. Android has already lifted our finger. */
    private fun interrupted() {
        if (!isDown) return // Our own cancel().
        main.removeCallbacks(stalled)
        main.removeCallbacks(lift)
        stroke = null
        playing = false
        ending = false
        onInterrupted()
    }

    private fun setPosition(newX: Float, newY: Float) {
        // Android refuses paths with negative coordinates.
        x = newX.coerceAtLeast(0f)
        y = newY.coerceAtLeast(0f)
    }

    private fun line(fromX: Float, fromY: Float, toX: Float, toY: Float) = Path().apply {
        moveTo(fromX.coerceAtLeast(0f), fromY.coerceAtLeast(0f))
        if (fromX != toX || fromY != toY) lineTo(toX.coerceAtLeast(0f), toY.coerceAtLeast(0f))
    }

    private fun gesture(stroke: StrokeDescription): GestureDescription =
        GestureDescription.Builder().addStroke(stroke).build()

    private companion object {
        const val TAG = "TouchInjector"
        const val TAP_MS = 40L

        /** Shorter follows faster, but each segment costs a round trip to the system. */
        const val SEGMENT_MS = 16L
        const val LONGEST_SEGMENT_MS = 40L
        const val FLING_MS = 80L
        const val TURN_MS = 140L
        const val PAGE_MS = 320L
        const val REST_MS = 160L
        const val STALLED_MS = 3000L

        /** Far outside every display. */
        const val OFF_SCREEN = 20_000f
    }
}
