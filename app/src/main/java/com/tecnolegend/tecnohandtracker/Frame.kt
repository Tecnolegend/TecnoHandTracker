package com.tecnolegend.tecnohandtracker

import com.google.mediapipe.tasks.vision.handlandmarker.HandLandmarkerResult
import java.nio.FloatBuffer

/** Layout of the native buffers. Must match `rust/jni/src/lib.rs`. */
object Frame {
    const val X = 0
    const val Y = 1
    const val VISIBLE = 2
    const val PINCH = 3
    const val HOLD = 4
    const val HOLD_PROGRESS = 5
    const val EVENT = 6
    const val ACTION = 7
    const val PAUSED = 8

    /** Thumb to index distance in palm lengths, or -1 without a hand. */
    const val PINCH_DISTANCE = 9
    const val TIP_X = 10
    const val TIP_Y = 11

    /** Where the event happens. Differs from the cursor while scrolling. */
    const val TOUCH_X = 12
    const val TOUCH_Y = 13

    /** With [UP]: speed of a flick in screens per second, or 0. */
    const val FLING_X = 14
    const val FLING_Y = 15

    /** The button that auto aim points at, or four zeros. */
    const val TARGET_LEFT = 16
    const val TARGET_TOP = 17
    const val TARGET_RIGHT = 18
    const val TARGET_BOTTOM = 19

    /** Finger that touches the thumb: 0 for none, 1 index, 2 middle, 3 ring. */
    const val GRIP = 20
    const val LANDMARKS = 21

    const val LANDMARK_COUNT = 21
    /** Input: x and y of every landmark, then x, y and z of every world landmark. */
    const val INPUT_FLOATS = LANDMARK_COUNT * 5
    const val OUTPUT_FLOATS = LANDMARKS + LANDMARK_COUNT * 2

    // Values of EVENT.
    const val NONE = 0
    const val TAP = 1
    const val DOWN = 2
    const val MOVE = 3
    const val UP = 4
    const val CANCEL = 5
    const val TRIGGER = 6

    // Values of ACTION.
    const val BACK = 1
    const val HOME = 2
    const val RECENTS = 3
    const val PAUSE_RESUME = 4
    const val NOTIFICATIONS = 5
    const val QUICK_SETTINGS = 6
    const val PLAY_PAUSE = 7
    const val NEXT_TRACK = 8
    const val PREVIOUS_TRACK = 9
    const val VOLUME_UP = 10
    const val VOLUME_DOWN = 11
    const val PAGE_DOWN = 12
    const val PAGE_UP = 13
    const val NEXT_PAGE = 14
    const val PREVIOUS_PAGE = 15
    const val SCREENSHOT = 16
    const val LOCK_SCREEN = 17

    fun putHand(input: FloatBuffer, result: HandLandmarkerResult) {
        val points = result.landmarks()[0]
        val world = result.worldLandmarks()[0]
        for (i in 0 until LANDMARK_COUNT) {
            input.put(i * 2, points[i].x())
            input.put(i * 2 + 1, points[i].y())
            val at = LANDMARK_COUNT * 2 + i * 3
            input.put(at, world[i].x())
            input.put(at + 1, world[i].y())
            input.put(at + 2, world[i].z())
        }
    }
}
