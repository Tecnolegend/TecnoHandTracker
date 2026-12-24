package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.view.View

/**
 * Draws the detected hand in a corner, with what the app makes of it. Only points and lines: the
 * camera picture itself is never shown or kept.
 */
class HandView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val points = FloatArray(Frame.LANDMARK_COUNT * 2)
    private val lines = FloatArray(BONES.size * 2)
    private var hasHand = false
    private var grip = 0

    /** A gesture is recognized. Then the card is red, like the app while it sees a hand. */
    private var known = false

    /** The gesture in words. */
    var label = ""
        private set

    private val card = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = DARK }
    private val bone = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = 4 * dp
        strokeCap = Paint.Cap.ROUND
        color = 0xFFFFFFFF.toInt()
    }
    private val joint = Paint(Paint.ANTI_ALIAS_FLAG)
    private var jointColor = 0
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 14 * dp * resources.configuration.fontScale
        textAlign = Paint.Align.CENTER
        typeface = Typeface.create("sans-serif", Typeface.BOLD)
        color = 0xFFFFFFFF.toInt()
    }

    init {
        visibility = GONE
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    fun setColor(color: Int) {
        jointColor = color
        invalidate()
    }

    fun show(frame: FrameMailbox.Slot) {
        hasHand = frame.hasHand
        grip = if (hasHand) frame.grip else 0
        known = grip > 0 || (hasHand && !frame.paused && frame.hold > 0)
        frame.landmarks.copyInto(points)
        label = when {
            frame.paused -> "Paused"
            !hasHand -> "No hand"
            grip == 1 -> "Click or drag"
            grip == 2 -> "Scroll down"
            grip == 3 -> "Scroll up"
            frame.hold in 1..HOLDS.size -> HOLDS[frame.hold - 1]
            frame.visible -> "Pointing"
            else -> "Hand found"
        }
        visibility = VISIBLE
        invalidate()
    }

    fun hide() {
        visibility = GONE
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) =
        setMeasuredDimension((WIDTH_DP * dp).toInt(), ((WIDTH_DP * 4 / 3 + LABEL_DP) * dp).toInt())

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height - LABEL_DP * dp
        card.color = if (known) context.getColor(R.color.accent) else DARK
        // A red point would not show up on red.
        joint.color = if (known) DARK or (0xFF shl 24) else jointColor
        canvas.drawRoundRect(0f, 0f, w, height.toFloat(), 24 * dp, 24 * dp, card)
        canvas.drawText(label, w / 2, height - 12 * dp, text)
        if (!hasHand) return
        for (i in BONES.indices) {
            lines[i * 2] = points[BONES[i] * 2] * w
            lines[i * 2 + 1] = points[BONES[i] * 2 + 1] * h
        }
        canvas.save()
        canvas.clipRect(0f, 0f, w, h)
        canvas.drawLines(lines, bone)
        for (i in 0 until Frame.LANDMARK_COUNT) {
            // The thumb and the finger that touches it stand out.
            val touches = grip > 0 && (i == THUMB_TIP || i == THUMB_TIP + grip * 4)
            canvas.drawCircle(points[i * 2] * w, points[i * 2 + 1] * h, (if (touches) 7f else 3f) * dp, joint)
        }
        canvas.restore()
    }

    override fun hasOverlappingRendering() = false

    private companion object {
        const val WIDTH_DP = 120
        const val LABEL_DP = 34
        const val DARK = 0xE60B0B0D.toInt()
        const val THUMB_TIP = 4

        /** In the order of the values of [Frame.HOLD]. */
        val HOLDS = arrayOf(
            "Thumb up", "Open hand", "Two fingers", "Fist", "Thumb down", "Phone sign", "Horns", "Three fingers",
        )

        /** Start and end of every line. */
        val BONES = intArrayOf(
            0, 1, 1, 2, 2, 3, 3, 4,
            0, 5, 5, 6, 6, 7, 7, 8,
            5, 9, 9, 10, 10, 11, 11, 12,
            9, 13, 13, 14, 14, 15, 15, 16,
            13, 17, 17, 18, 18, 19, 19, 20,
            0, 17,
        )
    }
}
