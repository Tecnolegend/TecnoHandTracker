package com.tecnolegend.tecnohandtracker

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.View
import android.view.animation.PathInterpolator
import kotlin.math.hypot
import kotlin.math.max

/**
 * Full-screen red and black wave: outwards from the cursor when an app opens, inwards when it
 * closes. Purely decorative: touches pass through and a new wave replaces the running one.
 */
class TransitionView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = context.getColor(R.color.background) }
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = context.getColor(R.color.accent)
    }

    private var centerX = 0f
    private var centerY = 0f
    private var reach = 0f
    private var opening = true
    private var strength = 1f
    private var progress = 1f

    private val animator = ValueAnimator.ofFloat(0f, 1f).apply {
        interpolator = PathInterpolator(0.3f, 0f, 0.2f, 1f)
        addUpdateListener {
            progress = it.animatedValue as Float
            if (progress >= 1f) visibility = INVISIBLE else invalidate()
        }
    }

    init {
        // Not GONE: such a view is never measured, so it would have no size to draw in.
        visibility = INVISIBLE
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    /** [style] is the "transitions" setting. */
    fun play(opening: Boolean, x: Float, y: Float, style: String) {
        // Also respects the system setting that removes animations.
        if (style == "off" || !ValueAnimator.areAnimatorsEnabled() || width == 0) return
        animator.cancel()
        this.opening = opening
        strength = if (style == "subtle") 0.45f else 1f
        centerX = x
        centerY = y
        reach = hypot(max(x, width - x), max(y, height - y))
        progress = 0f
        visibility = VISIBLE
        animator.duration = if (style == "subtle") 250 else 320
        animator.start()
    }

    fun stop() {
        animator.cancel()
        visibility = INVISIBLE
    }

    override fun onDraw(canvas: Canvas) {
        val radius = reach * if (opening) progress else 1f - progress
        // Opening clears up as it grows; closing gathers before it vanishes.
        val fade = if (opening) 1f - progress else 1f - progress * progress
        fill.alpha = (225 * strength * fade).toInt()
        edge.alpha = (255 * strength * fade).toInt()
        val band = (10 + 34 * strength * fade) * dp
        edge.strokeWidth = band
        canvas.drawCircle(centerX, centerY, radius, fill)
        canvas.drawCircle(centerX, centerY, radius, edge)
    }
}
