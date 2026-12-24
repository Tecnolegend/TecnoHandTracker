package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View

/** Frames the button that auto aim points at. */
class TargetView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val rect = RectF()
    private val next = RectF()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2.5f * dp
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
        visibility = VISIBLE
        invalidate()
    }

    fun hide() {
        if (visibility != GONE) visibility = GONE
    }

    override fun onDraw(canvas: Canvas) {
        val corner = minOf(14 * dp, rect.height() / 2)
        canvas.drawRoundRect(rect, corner, corner, fill)
        canvas.drawRoundRect(rect, corner, corner, line)
    }

    override fun hasOverlappingRendering() = false
}
