package com.tecnolegend.tecnohandtracker

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.os.Build
import android.view.Choreographer
import android.view.View
import android.view.animation.DecelerateInterpolator

/**
 * Red ring with a white core. Moves on every refresh of the screen, not only when a camera picture
 * arrives. Moving only changes translation, so it is never redrawn for that.
 */
class CursorView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val radius = 13 * dp
    private val accent = context.getColor(R.color.accent)
    private val pausedColor = context.getColor(R.color.muted)

    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 3.5f * dp
    }

    /** Keeps the cursor visible on red and white backgrounds. */
    private val outline = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 6 * dp
        color = 0x66000000
    }
    private val core = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFFFFFFF.toInt() }
    private val progressPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 4 * dp
        strokeCap = Paint.Cap.ROUND
        color = 0xFFFFFFFF.toInt()
    }
    private val ripplePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = accent
    }

    private val glide = Glide()
    private var gliding = false
    private val onRefresh = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            val moving = glide.advance(frameTimeNanos)
            translationX = glide.x - width / 2f
            translationY = glide.y - height / 2f
            gliding = moving && isAttachedToWindow
            if (gliding) Choreographer.getInstance().postFrameCallback(this)
        }
    }

    private var pinch = 0f
    private var hold = 0f
    private var paused = false
    private var shown = false
    private var ripple = 1f

    private val rippleAnimator = ValueAnimator.ofFloat(0f, 1f).apply {
        duration = 320
        interpolator = DecelerateInterpolator()
        addUpdateListener {
            ripple = it.animatedValue as Float
            invalidate()
        }
    }

    init {
        alpha = 0f
        if (Build.VERSION.SDK_INT >= 35) requestedFrameRate = REQUESTED_FRAME_RATE_CATEGORY_HIGH
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val size = (SIZE_DP * dp).toInt()
        setMeasuredDimension(size, size)
    }

    /** [x] and [y] are the cursor position inside the parent, measured at [sensorNs]. */
    fun update(x: Float, y: Float, sensorNs: Long, visible: Boolean, pinch: Float, hold: Float, paused: Boolean) {
        val show = visible || hold > 0f
        if (show) {
            if (!shown) glide.reset()
            glide.sample(x, y, sensorNs, System.nanoTime(), dp)
            if (!gliding) {
                gliding = true
                Choreographer.getInstance().postFrameCallback(onRefresh)
            }
        }
        if (show != shown) {
            shown = show
            animate().alpha(if (show) 1f else 0f).setDuration(if (show) 90 else 220).start()
        }
        if (this.pinch != pinch || this.hold != hold || this.paused != paused) {
            this.pinch = pinch
            this.hold = hold
            this.paused = paused
            invalidate()
        }
    }

    fun hide() = update(0f, 0f, 0L, visible = false, pinch = 0f, hold = 0f, paused = false)

    fun ripple() {
        rippleAnimator.cancel()
        rippleAnimator.start()
    }

    override fun onDraw(canvas: Canvas) {
        val c = width / 2f
        val r = radius * (1f - 0.42f * pinch)
        canvas.drawCircle(c, c, r, outline)
        ring.color = if (paused) pausedColor else accent
        canvas.drawCircle(c, c, r, ring)
        canvas.drawCircle(c, c, 4 * dp * (1f + 0.25f * pinch), core)
        if (hold > 0f) {
            val h = radius + 9 * dp
            canvas.drawCircle(c, c, h, outline)
            canvas.drawArc(c - h, c - h, c + h, c + h, -90f, 360f * hold, false, progressPaint)
        }
        if (ripple < 1f) {
            ripplePaint.strokeWidth = 4 * dp * (1f - ripple)
            ripplePaint.alpha = (255 * (1f - ripple)).toInt()
            canvas.drawCircle(c, c, radius + ripple * 28 * dp, ripplePaint)
        }
    }

    override fun hasOverlappingRendering() = false

    private companion object {
        /** Room for the ripple. */
        const val SIZE_DP = 96
    }
}
