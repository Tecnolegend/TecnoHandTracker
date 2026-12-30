package com.tecnolegend.tecnohandtracker

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.os.Build
import android.view.Choreographer
import android.view.View
import android.view.animation.DecelerateInterpolator
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min

/**
 * The cursor, in the shape, color and size chosen in the settings. Moves on every refresh of the screen, not only when a camera picture
 * arrives. Moving only changes translation, so it is never redrawn for that.
 */
class CursorView(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private var shape = "ring"
    private var accent = context.getColor(R.color.accent)

    /** One dp at the chosen size. */
    private var unit = dp
    private val radius get() = 13 * unit
    private val arrow = Path()
    private val pausedColor = context.getColor(R.color.muted)

    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
    }

    /** Keeps the cursor visible on red and white backgrounds. */
    private val outline = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = 0x66000000
    }
    private val core = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFFFFFFF.toInt() }
    private val pressPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val progressPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 4 * dp
        strokeCap = Paint.Cap.ROUND
        color = 0xFFFFFFFF.toInt()
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeJoin = Paint.Join.ROUND
        color = 0xFFFFFFFF.toInt()
    }
    private val ripplePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
    }

    private val glide = Glide()
    private var gliding = false
    private val onRefresh = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            val moving = glide.advance(frameTimeNanos)
            translationX = glide.x - width / 2f
            translationY = glide.y - height / 2f
            followFinger()
            gliding = moving && isAttachedToWindow
            if (gliding) Choreographer.getInstance().postFrameCallback(this)
        }
    }

    // While something is dragged the ring stands still, and the core leans towards the finger.
    private var pressed = false
    private var wantedX = 0f
    private var wantedY = 0f
    private var leanX = 0f
    private var leanY = 0f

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
        setStyle(shape, accent, 1f)
        alpha = 0f
        if (Build.VERSION.SDK_INT >= 35) requestedFrameRate = REQUESTED_FRAME_RATE_CATEGORY_HIGH
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    /** [size] multiplies the normal size. The names of the shapes are defined in Rust. */
    fun setStyle(shape: String, color: Int, size: Float) {
        this.shape = shape
        accent = color
        unit = dp * size
        ring.strokeWidth = 3.5f * unit
        outline.strokeWidth = 6 * unit
        edge.strokeWidth = 2 * unit
        ripplePaint.color = color
        pressPaint.color = color
        pressPaint.alpha = 130
        invalidate()
    }

    /** How much of the delay is made up for, 0 to 1. */
    fun setAhead(share: Float) {
        glide.lead = Glide.leadFor(share)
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

    /** A virtual finger is down, [dx] and [dy] pixels away from the cursor. */
    fun press(dx: Float, dy: Float) {
        val distance = hypot(dx, dy)
        val reach = min(1f, distance / (LEAN_FULL_DP * dp)) * LEAN_DP * dp
        wantedX = if (distance > 0f) dx / distance * reach else 0f
        wantedY = if (distance > 0f) dy / distance * reach else 0f
        if (pressed) return
        pressed = true
        invalidate()
    }

    fun release() {
        wantedX = 0f
        wantedY = 0f
        if (!pressed) return
        pressed = false
        invalidate()
    }

    private fun followFinger() {
        val x = (wantedX - leanX) * LEAN_FOLLOW
        val y = (wantedY - leanY) * LEAN_FOLLOW
        if (abs(x) + abs(y) < 0.1f) return
        leanX += x
        leanY += y
        invalidate()
    }

    fun hide() = update(0f, 0f, 0L, visible = false, pinch = 0f, hold = 0f, paused = false)

    fun ripple() {
        rippleAnimator.cancel()
        rippleAnimator.start()
    }

    override fun onDraw(canvas: Canvas) {
        val c = width / 2f
        val r = radius * (1f - 0.42f * pinch)
        val color = if (paused) pausedColor else accent
        ring.color = color
        fill.color = color
        when (shape) {
            "dot" -> {
                canvas.drawCircle(c, c, r * 0.75f, outline)
                canvas.drawCircle(c, c, r * 0.75f, fill)
                canvas.drawCircle(c, c, r * 0.75f, edge)
            }
            "arrow" -> drawArrow(canvas, c, unit * (1f - 0.2f * pinch))
            "cross" -> {
                drawArms(canvas, c, r * 0.4f, r * 1.25f, outline)
                drawArms(canvas, c, r * 0.4f, r * 1.25f, ring)
            }
            "target" -> {
                canvas.drawCircle(c, c, r, outline)
                drawArms(canvas, c, r * 0.65f, r * 1.4f, outline)
                canvas.drawCircle(c, c, r, ring)
                drawArms(canvas, c, r * 0.65f, r * 1.4f, ring)
            }
            else -> {
                canvas.drawCircle(c, c, r, outline)
                canvas.drawCircle(c, c, r, ring)
            }
        }
        if (pressed) canvas.drawCircle(c, c, r, pressPaint)
        // While dragging every shape shows the leaning core.
        val coreSize = if (pressed || shape == "ring") 4f else if (shape == "cross" || shape == "target") 2f else 0f
        if (coreSize > 0f) canvas.drawCircle(c + leanX, c + leanY, coreSize * unit * (1f + 0.25f * pinch), core)
        if (hold > 0f) {
            val h = radius + 9 * unit
            canvas.drawCircle(c, c, h, outline)
            canvas.drawArc(c - h, c - h, c + h, c + h, -90f, 360f * hold, false, progressPaint)
        }
        if (ripple < 1f) {
            ripplePaint.strokeWidth = 4 * dp * (1f - ripple)
            ripplePaint.alpha = (255 * (1f - ripple)).toInt()
            canvas.drawCircle(c, c, radius + ripple * 28 * dp, ripplePaint)
        }
    }

    /** The tip is the point it aims at. The same outline as `art.rs` uses. */
    private fun drawArrow(canvas: Canvas, c: Float, k: Float) {
        arrow.rewind()
        arrow.moveTo(c, c)
        arrow.lineTo(c, c + 29 * k)
        arrow.lineTo(c + 7.5f * k, c + 21.5f * k)
        arrow.lineTo(c + 20 * k, c + 20 * k)
        arrow.close()
        canvas.drawPath(arrow, outline)
        canvas.drawPath(arrow, fill)
        canvas.drawPath(arrow, edge)
    }

    private fun drawArms(canvas: Canvas, c: Float, from: Float, to: Float, paint: Paint) {
        canvas.drawLine(c + from, c, c + to, c, paint)
        canvas.drawLine(c - from, c, c - to, c, paint)
        canvas.drawLine(c, c + from, c, c + to, paint)
        canvas.drawLine(c, c - from, c, c - to, paint)
    }

    override fun hasOverlappingRendering() = false

    private companion object {
        /** Room for the ripple around the largest cursor. */
        const val SIZE_DP = 120

        /** How far the core leans, and the finger distance at which it leans all the way. */
        const val LEAN_DP = 20
        const val LEAN_FULL_DP = 120
        const val LEAN_FOLLOW = 0.3f
    }
}
