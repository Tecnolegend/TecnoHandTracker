package com.tecnolegend.tecnohandtracker

import android.accessibilityservice.AccessibilityService
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.media.AudioManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.Display
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.widget.FrameLayout
import android.widget.TextView
import java.nio.FloatBuffer
import java.util.Locale

/**
 * Shows the cursor above everything and turns hand gestures into touches and system actions.
 * Normally the only event it receives says which app came to the front. Only while auto aim is
 * switched on does it look for buttons, see [AimScanner].
 */
class ControlService : AccessibilityService() {
    private val main = Handler(Looper.getMainLooper())
    private val mailbox = FrameMailbox()
    private val apply = Runnable(::applyFrame)

    private var overlay: Overlay? = null
    private var injector: TouchInjector? = null
    private var scanner: AimScanner? = null
    private lateinit var transitions: SettingsStore.Values
    private var launchers = emptySet<String>()
    private var frontPackage = ""

    /** No gestures until then, so a finger on the screen always wins. */
    private var blockedUntil = 0L
    private var ownTouchUntil = 0L
    private var lastTapAt = 0L
    private var lastTapX = 0f
    private var lastTapY = 0f
    private var lastWaveAt = 0L
    private var screenWidth = 1f
    private var screenHeight = 1f
    private var cursorX = 0f
    private var cursorY = 0f

    /** The view that everything is drawn in. */
    private inner class Overlay(context: Context) : FrameLayout(context) {
        val transition = TransitionView(context)
        val target = TargetView(context)
        val cursor = CursorView(context)
        val hud = TextView(context)
        val hand = HandView(context)

        private val origin = IntArray(2)
        private var measuring = false
        private var sensorNs = 0L
        private val onCommitted = Runnable {
            measuring = false
            Tracker.service?.tracker?.stats?.shown(SystemClock.elapsedRealtimeNanos() - sensorNs)
        }

        init {
            val dp = resources.displayMetrics.density
            hud.setTextColor(getColor(R.color.white))
            hud.background = android.graphics.drawable.GradientDrawable().apply {
                setColor(0xE60B0B0D.toInt())
                cornerRadius = 16 * dp
            }
            hud.textSize = 12f
            hud.fontFeatureSettings = "tnum" // Digits of one width, so nothing jumps.
            val pad = (8 * dp).toInt()
            hud.setPadding(pad, pad, pad, pad)
            hud.visibility = GONE
            addView(transition, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
            val hudParams = LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
            hudParams.gravity = Gravity.TOP or Gravity.START
            hudParams.topMargin = (64 * dp).toInt()
            hudParams.leftMargin = pad
            addView(hud, hudParams)
            val handParams = LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
            handParams.gravity = Gravity.TOP or Gravity.END
            handParams.topMargin = (64 * dp).toInt()
            handParams.rightMargin = pad
            addView(hand, handParams)
            addView(target, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
            addView(cursor, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT))
        }

        /** Converts display to view coordinates; they differ if the window was moved or cut. */
        fun offsetX(): Float {
            getLocationOnScreen(origin)
            return origin[0].toFloat()
        }

        fun offsetY(): Float = origin[1].toFloat()

        /** Measures until the frame with the new cursor position goes to the display. */
        fun measureLatency(newSensorNs: Long) {
            if (measuring || !isAttachedToWindow || !isHardwareAccelerated) return
            measuring = true
            sensorNs = newSensorNs
            viewTreeObserver.registerFrameCommitCallback(onCommitted)
            invalidate() // Without a new frame there would be no callback.
        }

        @SuppressLint("ClickableViewAccessibility") // Only outside touches arrive; nothing to click.
        override fun onTouchEvent(event: MotionEvent): Boolean {
            if (event.actionMasked == MotionEvent.ACTION_OUTSIDE) onOutsideTouch()
            return false
        }
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        launchers = findLaunchers()
        injector = TouchInjector(this, main, ::blockTouches)
        measureScreen()
        addOverlay()
        onSettings(Tracker.settings(this))
        Tracker.control = this
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        measureScreen()
    }

    private fun measureScreen() {
        val bounds = getSystemService(WindowManager::class.java).maximumWindowMetrics.bounds
        screenWidth = bounds.width().toFloat()
        screenHeight = bounds.height().toFloat()
    }

    private fun addOverlay() {
        val view = Overlay(this)
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
                WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            PixelFormat.TRANSLUCENT,
        )
        params.title = "TecnoHandTracker cursor"
        params.fitInsetsTypes = 0
        params.layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        try {
            getSystemService(WindowManager::class.java).addView(view, params)
            overlay = view
        } catch (e: WindowManager.BadTokenException) {
            Log.e(TAG, "The cursor overlay was refused", e)
        }
    }

    fun onSettings(settings: SettingsStore) {
        transitions = settings.values
        updateScanner(transitions.autoAim)
        overlay?.target?.setColor(transitions.cursorColor)
        overlay?.cursor?.setStyle(transitions.cursorShape, transitions.cursorColor, transitions.cursorSize)
        overlay?.cursor?.setAhead(transitions.ahead)
        overlay?.hand?.setColor(transitions.cursorColor)
        if (!transitions.showHand) overlay?.hand?.hide()
        main.removeCallbacks(updateHud)
        updateHud.run()
    }

    /** What auto aim found last: left, top, right and bottom of each target, 0 to 1. */
    var aimTargets = FloatArray(0)
        private set
    val aimScanMs: Long get() = scanner?.lastScanMs ?: 0

    private fun updateScanner(on: Boolean) {
        if (on == (scanner != null)) return
        scanner?.close()
        scanner = if (on) AimScanner(this, main, ::onTargets) else null
        onTargets(FloatArray(0))
        // Only then does Android tell us that something on the screen changed.
        val info = serviceInfo ?: return
        info.eventTypes = if (on) {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED or
                AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED or
                AccessibilityEvent.TYPE_VIEW_SCROLLED
        } else {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
        }
        serviceInfo = info
    }

    private fun onTargets(edges: FloatArray) {
        aimTargets = edges
        Tracker.service?.tracker?.setTargets(edges)
    }

    private fun scanForTargets() {
        if (Tracker.state != Tracker.State.RUNNING || LandmarkFeed.isPractice) return
        scanner?.request(screenWidth, screenHeight)
    }

    /** Called on the camera result thread. */
    fun onFrame(frame: FloatBuffer, sensorNs: Long) {
        if (mailbox.put(frame, sensorNs)) main.post(apply)
    }

    private fun applyFrame() {
        val overlay = overlay ?: return
        val frame = mailbox.take()
        val width = screenWidth
        val height = screenHeight
        cursorX = frame.x * width
        cursorY = frame.y * height
        overlay.cursor.update(
            cursorX - overlay.offsetX(),
            cursorY - overlay.offsetY(),
            frame.sensorNs,
            frame.visible,
            frame.pinch,
            frame.holdProgress,
            frame.paused,
        )
        if (frame.visible) {
            requestSmoothScreen(!transitions.batterySaver)
            overlay.measureLatency(frame.sensorNs)
        }
        if (transitions.showHand) overlay.hand.show(frame)
        val t = frame.target
        if (frame.visible && !LandmarkFeed.isPractice) {
            val left = overlay.offsetX()
            val top = overlay.offsetY()
            overlay.target.show(
                t[0] * width - left, t[1] * height - top, t[2] * width - left, t[3] * height - top,
            )
            // Not every app reports its changes.
            val idle = SystemClock.uptimeMillis() - (scanner?.requestedAt ?: 0)
            if (idle > RESCAN_MS) scanForTargets()
        } else {
            overlay.target.hide()
        }
        if (LandmarkFeed.isPractice) {
            for (i in 0 until frame.eventCount) {
                if (frame.events[i] == Frame.TAP || frame.events[i] == Frame.TRIGGER) overlay.cursor.ripple()
            }
            return
        }
        for (i in 0 until frame.eventCount) {
            if (frame.events[i] == Frame.UP) injector?.fling(frame.flingX[i] * width, frame.flingY[i] * height)
            handle(frame.events[i], frame.actions[i], frame.eventX[i] * width, frame.eventY[i] * height)
        }
    }

    private fun fastestRate(display: Display?): Float {
        val current = display?.mode ?: return 0f
        return display.supportedModes
            .filter { it.physicalWidth == current.physicalWidth && it.physicalHeight == current.physicalHeight }
            .maxOf { it.refreshRate }
    }

    /** Many phones drop to 60 Hz when nobody touches the glass, which makes the cursor stutter. */
    private fun requestSmoothScreen(on: Boolean) {
        val overlay = overlay ?: return
        val params = overlay.layoutParams as? WindowManager.LayoutParams ?: return
        val rate = if (on) fastestRate(overlay.display) else 0f
        if (params.preferredRefreshRate == rate) return
        params.preferredRefreshRate = rate
        getSystemService(WindowManager::class.java).updateViewLayout(overlay, params)
    }

    private fun handle(event: Int, action: Int, x: Float, y: Float) {
        val injector = injector ?: return
        val now = SystemClock.uptimeMillis()
        val blocked = now < blockedUntil
        when (event) {
            Frame.TAP -> if (!blocked) {
                rememberTap(x, y, now)
                ownTouchUntil = now + OWN_TOUCH_MS
                injector.tap(x, y)
                overlay?.cursor?.ripple()
            }

            Frame.DOWN -> if (!blocked) {
                rememberTap(x, y, now)
                injector.down(x, y)
                overlay?.cursor?.press(0f, 0f)
            }

            Frame.MOVE -> {
                if (injector.isDown) overlay?.cursor?.press(x - cursorX, y - cursorY)
                injector.move(x, y)
            }

            Frame.UP -> {
                ownTouchUntil = now + OWN_TOUCH_MS
                injector.up()
                overlay?.cursor?.release()
            }

            Frame.CANCEL -> {
                ownTouchUntil = now + OWN_TOUCH_MS
                injector.cancel()
                overlay?.cursor?.release()
            }

            Frame.TRIGGER -> trigger(action)
        }
    }

    private fun rememberTap(x: Float, y: Float, now: Long) {
        lastTapX = x
        lastTapY = y
        lastTapAt = now
    }

    private fun trigger(action: Int) {
        overlay?.cursor?.ripple()
        val global = when (action) {
            Frame.BACK -> GLOBAL_ACTION_BACK
            Frame.HOME -> GLOBAL_ACTION_HOME
            Frame.RECENTS -> GLOBAL_ACTION_RECENTS
            Frame.NOTIFICATIONS -> GLOBAL_ACTION_NOTIFICATIONS
            Frame.QUICK_SETTINGS -> GLOBAL_ACTION_QUICK_SETTINGS
            Frame.SCREENSHOT -> GLOBAL_ACTION_TAKE_SCREENSHOT
            Frame.LOCK_SCREEN -> GLOBAL_ACTION_LOCK_SCREEN
            Frame.PLAY_PAUSE -> return mediaKey(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
            Frame.NEXT_TRACK -> return mediaKey(KeyEvent.KEYCODE_MEDIA_NEXT)
            Frame.PREVIOUS_TRACK -> return mediaKey(KeyEvent.KEYCODE_MEDIA_PREVIOUS)
            Frame.VOLUME_UP -> return changeVolume(AudioManager.ADJUST_RAISE)
            Frame.VOLUME_DOWN -> return changeVolume(AudioManager.ADJUST_LOWER)
            Frame.PAGE_DOWN -> return turnPage(0f, -1f)
            Frame.PAGE_UP -> return turnPage(0f, 1f)
            Frame.NEXT_PAGE -> return turnPage(-1f, 0f)
            Frame.PREVIOUS_PAGE -> return turnPage(1f, 0f)
            else -> return // Pausing already happened in the engine.
        }
        if (!performGlobalAction(global)) Log.w(TAG, "Global action $global was refused")
        // Starts the wave with the gesture instead of waiting for the launcher to report.
        if (action == Frame.HOME && frontPackage !in launchers) wave(opening = false)
    }

    private val audio by lazy { getSystemService(AudioManager::class.java) }

    /** Goes to the app that plays, or played last, like the button of a headset. */
    private fun mediaKey(code: Int) {
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        audio.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    }

    private fun changeVolume(direction: Int) =
        audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, direction, AudioManager.FLAG_SHOW_UI)

    /** A swipe across the middle of the screen. Up and down it stops at the end, so nobody loses the line. */
    private fun turnPage(wayX: Float, wayY: Float) {
        val now = SystemClock.uptimeMillis()
        if (now < blockedUntil) return
        ownTouchUntil = now + OWN_TOUCH_MS
        val fromX = screenWidth * (0.5f - wayX * PAGE_SWIPE)
        val fromY = screenHeight * (0.5f - wayY * PAGE_SWIPE)
        injector?.swipe(fromX, fromY, screenWidth - fromX, screenHeight - fromY, rolls = wayX != 0f)
    }

    /** A touch in progress ended outside a camera frame. Main thread. */
    fun onTouchEnded(event: Int) = handle(event, 0, cursorX, cursorY)

    fun releaseTouch() {
        injector?.cancel()
    }

    fun onTrackingStopped() {
        mailbox.clear()
        main.removeCallbacks(apply)
        injector?.cancel()
        overlay?.cursor?.release()
        overlay?.cursor?.hide()
        overlay?.target?.hide()
        requestSmoothScreen(false)
        overlay?.hud?.visibility = android.view.View.GONE
        overlay?.hand?.hide()
    }

    private fun onOutsideTouch() {
        val injector = injector ?: return
        // Our own touches arrive here too.
        if (injector.isDown || SystemClock.uptimeMillis() < ownTouchUntil) return
        blockTouches()
    }

    private fun blockTouches() {
        blockedUntil = SystemClock.uptimeMillis() + FINGER_PRIORITY_MS
        overlay?.cursor?.release()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent) {
        scanForTargets()
        if (event.eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) return
        val app = event.packageName?.toString() ?: return
        if (app == frontPackage || app == "android" || app == SYSTEM_UI || app == keyboardPackage()) return
        val first = frontPackage.isEmpty()
        val wasHome = frontPackage in launchers
        frontPackage = app
        if (first || Tracker.state != Tracker.State.RUNNING) return
        val home = app in launchers
        if (home != wasHome || !home) wave(opening = !home)
    }

    /** For tests: what the picture of the hand says, or null while it is hidden. */
    val handLabel: String? get() = overlay?.hand?.takeIf { it.visibility == android.view.View.VISIBLE }?.label

    /** For tests: screenshots are too slow to catch it reliably. */
    val isWavePlaying: Boolean get() = overlay?.transition?.visibility == android.view.View.VISIBLE

    private fun wave(opening: Boolean) {
        val overlay = overlay ?: return
        val now = SystemClock.uptimeMillis()
        if (!opening && now - lastWaveAt < SAME_WAVE_MS) return
        lastWaveAt = now
        val style = if (transitions.reduceMotion) "off" else transitions.transitions
        val tapped = opening && now - lastTapAt < TAP_ORIGIN_MS
        val x = if (tapped) lastTapX else cursorX
        val y = if (tapped) lastTapY else cursorY
        overlay.transition.play(opening, x - overlay.offsetX(), y - overlay.offsetY(), style)
    }

    private fun keyboardPackage(): String? =
        Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
            ?.substringBefore('/')

    private fun findLaunchers(): Set<String> {
        val home = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        return packageManager.queryIntentActivities(home, PackageManager.MATCH_DEFAULT_ONLY)
            .mapTo(HashSet()) { it.activityInfo.packageName }
            // Android's own settings contain a fallback launcher that is never really used.
            .apply { if (size > 1) remove("com.android.settings") }
    }

    private val updateHud = object : Runnable {
        override fun run() {
            val hud = overlay?.hud ?: return
            val tracker = Tracker.service?.tracker
            val show = transitions.showHud && tracker != null && Tracker.state == Tracker.State.RUNNING
            hud.visibility = if (show) android.view.View.VISIBLE else android.view.View.GONE
            if (show) {
                val s = tracker.stats.summary()
                hud.text = String.format(
                    Locale.ROOT,
                    "cursor    %.0f fps\ndetector  %.0f fps  %s\ncamera    %.0f fps  grain %.0f\ninference %.0f ms (p95 %.0f)\ntotal     %.0f ms (p95 %.0f)",
                    s.cursorFps, s.fps, tracker.detectorName, s.cameraFps, tracker.stats.grain,
                    s.inferenceMedian, s.inferenceP95,
                    s.totalMedian, s.totalP95,
                )
            }
            if (transitions.showHud) main.postDelayed(this, HUD_REFRESH_MS)
        }
    }

    override fun onInterrupt() {
        injector?.cancel()
    }

    override fun onUnbind(intent: Intent?): Boolean {
        shutDown()
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        shutDown()
        super.onDestroy()
    }

    private fun shutDown() {
        if (Tracker.control === this) Tracker.control = null
        main.removeCallbacksAndMessages(null)
        injector?.cancel()
        injector = null
        scanner?.close()
        scanner = null
        overlay?.let {
            it.transition.stop()
            getSystemService(WindowManager::class.java).removeViewImmediate(it)
        }
        overlay = null
    }

    private companion object {
        /** Half the length of a page swipe, as a share of the screen. The edges belong to Android. */
        const val PAGE_SWIPE = 0.28f
        const val TAG = "ControlService"
        const val SYSTEM_UI = "com.android.systemui"
        const val FINGER_PRIORITY_MS = 600L
        const val OWN_TOUCH_MS = 250L
        const val TAP_ORIGIN_MS = 1500L
        const val SAME_WAVE_MS = 700L
        const val HUD_REFRESH_MS = 500L
        const val RESCAN_MS = 1000L
    }
}
