package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.View

/** Marks the corners of the button that auto aim points at. */
class TargetView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val rect = RectF()
    private val next = RectF()
    private val arc = RectF()
    private val corners = Path()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 3.5f * dp
        strokeCap = Paint.Cap.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)

    init {
        visibility = GONE
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    fun setColor(color: Int) {
        line.color = color
        fill.color = color
        fill.alpha = 36
        invalidate()
    }

    /** In pixels of this view. Nothing is framed if [right] is not larger than [left]. */
    fun show(left: Float, top: Float, right: Float, bottom: Float) {
        if (right <= left) return hide()
        next.set(left, top, right, bottom)
        if (visibility == VISIBLE && next == rect) return
        rect.set(next)
        findCorners()
        visibility = VISIBLE
        invalidate()
    }

    fun hide() {
        if (visibility != GONE) visibility = GONE
    }

    /** A round corner and a short piece of both sides, four times. */
    private fun findCorners() {
        val r = minOf(14 * dp, rect.width() / 2, rect.height() / 2)
        val arm = r + minOf(8 * dp, (minOf(rect.width(), rect.height()) / 2 - r) / 2)
        corners.rewind()
        for (i in 0 until 4) {
            // Clockwise from the top left. The way in along x and y.
            val x = if (i == 0 || i == 3) rect.left else rect.right
            val y = if (i < 2) rect.top else rect.bottom
            val inX = if (i == 0 || i == 3) 1f else -1f
            val inY = if (i < 2) 1f else -1f
            arc.set(minOf(x, x + 2 * r * inX), minOf(y, y + 2 * r * inY), maxOf(x, x + 2 * r * inX), maxOf(y, y + 2 * r * inY))
            val along = i % 2 == 0
            if (along) corners.moveTo(x, y + arm * inY) else corners.moveTo(x + arm * inX, y)
            corners.arcTo(arc, 180f + 90f * i, 90f)
            if (along) corners.lineTo(x + arm * inX, y) else corners.lineTo(x, y + arm * inY)
        }
    }

    override fun onDraw(canvas: Canvas) {
        val corner = minOf(14 * dp, rect.height() / 2)
        canvas.drawRoundRect(rect, corner, corner, fill)
        canvas.drawPath(corners, line)
    }

    override fun hasOverlappingRendering() = false
}
