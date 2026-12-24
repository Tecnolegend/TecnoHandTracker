package com.tecnolegend.tecnohandtracker

import java.nio.FloatBuffer

/**
 * Hands results from the camera thread to the main thread without allocating. Only the newest
 * cursor position is kept, but events are never skipped: a lost "up" would leave a finger down.
 */
class FrameMailbox {
    class Slot {
        var x = 0f
        var y = 0f
        var visible = false
        var pinch = 0f
        var holdProgress = 0f
        var paused = false
        var sensorNs = 0L
        val target = FloatArray(4)
        var hasHand = false
        var hold = 0
        var grip = 0
        val landmarks = FloatArray(Frame.LANDMARK_COUNT * 2)
        var eventCount = 0
        val events = IntArray(CAPACITY)
        val actions = IntArray(CAPACITY)
        val eventX = FloatArray(CAPACITY)
        val eventY = FloatArray(CAPACITY)
        val flingX = FloatArray(CAPACITY)
        val flingY = FloatArray(CAPACITY)
    }

    private var filling = Slot()
    private var reading = Slot()
    private var waiting = false

    /** Returns true if the main thread has to be told. */
    @Synchronized
    fun put(frame: FloatBuffer, sensorNs: Long): Boolean {
        val s = filling
        s.x = frame.get(Frame.X)
        s.y = frame.get(Frame.Y)
        s.visible = frame.get(Frame.VISIBLE) != 0f
        s.pinch = frame.get(Frame.PINCH)
        s.holdProgress = frame.get(Frame.HOLD_PROGRESS)
        s.paused = frame.get(Frame.PAUSED) != 0f
        s.sensorNs = sensorNs
        for (i in 0 until 4) s.target[i] = frame.get(Frame.TARGET_LEFT + i)
        s.hasHand = frame.get(Frame.PINCH_DISTANCE) >= 0f
        s.hold = frame.get(Frame.HOLD).toInt()
        s.grip = frame.get(Frame.GRIP).toInt()
        for (i in s.landmarks.indices) s.landmarks[i] = frame.get(Frame.LANDMARKS + i)
        val event = frame.get(Frame.EVENT).toInt()
        if (event != Frame.NONE) add(s, event, frame)
        val notify = !waiting
        waiting = true
        return notify
    }

    private fun add(s: Slot, event: Int, frame: FloatBuffer) {
        val last = s.eventCount - 1
        val replaces = event == Frame.MOVE && last >= 0 && s.events[last] == Frame.MOVE
        val i = when {
            replaces -> last
            s.eventCount < CAPACITY -> s.eventCount++
            event == Frame.MOVE -> return
            else -> last // Main thread stuck for seconds: the newest event matters most.
        }
        s.events[i] = event
        s.actions[i] = frame.get(Frame.ACTION).toInt()
        s.eventX[i] = frame.get(Frame.TOUCH_X)
        s.eventY[i] = frame.get(Frame.TOUCH_Y)
        s.flingX[i] = frame.get(Frame.FLING_X)
        s.flingY[i] = frame.get(Frame.FLING_Y)
    }

    /** The result stays valid until the next call. */
    @Synchronized
    fun take(): Slot {
        val result = filling
        filling = reading
        reading = result
        filling.eventCount = 0
        waiting = false
        return result
    }

    @Synchronized
    fun clear() {
        filling.eventCount = 0
        waiting = false
    }

    private companion object {
        const val CAPACITY = 16
    }
}
