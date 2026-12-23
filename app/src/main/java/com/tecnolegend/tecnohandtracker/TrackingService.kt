package com.tecnolegend.tecnohandtracker

import android.Manifest
import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import android.view.Display
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleService
import com.tecnolegend.tecnohandtracker.Tracker.State
import java.nio.FloatBuffer

/**
 * Keeps the camera running while other apps are open. Must be started while the app is visible.
 * When the screen locks the camera is released but the service stays, because Android would not
 * allow a camera service to be started again from the background.
 */
class TrackingService : LifecycleService(), HandTracker.Listener {
    var tracker: HandTracker? = null
        private set

    private val main = Handler(Looper.getMainLooper())
    private var userPaused = false
    private var locked = false
    private var cameraReady = false

    @Volatile private var gesturePaused = false

    /** False once the camera should be off. A late frame must not bring the cursor back. */
    private var delivering = false
    private val deliveryLock = Any()

    private val screenReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = updateLock()
    }

    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(id: Int) = Unit
        override fun onDisplayRemoved(id: Int) = Unit
        override fun onDisplayChanged(id: Int) {
            if (id == Display.DEFAULT_DISPLAY) updateScreen()
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        when (intent?.action) {
            ACTION_STOP -> stopTracking()
            ACTION_PAUSE -> setUserPaused(true)
            ACTION_RESUME -> setUserPaused(false)
            else -> begin()
        }
        // Android may not restart a camera service on its own, so do not ask for it.
        return START_NOT_STICKY
    }

    private fun begin() {
        if (tracker != null) {
            setUserPaused(false)
            return
        }
        if (!hasCameraPermission(this)) {
            Tracker.setState(State.ERROR, "Camera permission is missing")
            stopSelf()
            return
        }
        createChannel()
        try {
            ServiceCompat.startForeground(
                this,
                NOTIFICATION_ID,
                notification(),
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA,
            )
        } catch (e: RuntimeException) { // Not visible, or a restriction by the manufacturer.
            Log.e(TAG, "Foreground service refused", e)
            Tracker.setState(State.ERROR, "Android did not allow the camera to start")
            stopSelf()
            return
        }
        Tracker.service = this
        tracker = HandTracker(this, this, Tracker.settings(this), this)
        updateScreen()
        getSystemService(DisplayManager::class.java).registerDisplayListener(displayListener, main)
        val filter = IntentFilter(Intent.ACTION_SCREEN_OFF)
        filter.addAction(Intent.ACTION_SCREEN_ON)
        filter.addAction(Intent.ACTION_USER_PRESENT)
        ContextCompat.registerReceiver(this, screenReceiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        locked = isLocked()
        updateCamera()
    }

    fun setUserPaused(paused: Boolean) {
        val tracker = tracker ?: return
        // Starting again always means tracking, also after a pause by gesture.
        val event = tracker.setPaused(false)
        if (event != Frame.NONE) Tracker.control?.onTouchEnded(event)
        gesturePaused = false
        userPaused = paused
        updateCamera()
    }

    fun onSettings(settings: SettingsStore) {
        tracker?.configure(settings)
    }

    fun stopTracking() {
        Tracker.setState(State.STOPPED)
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun updateLock() {
        val now = isLocked()
        if (now == locked) return
        locked = now
        updateCamera()
    }

    private fun isLocked(): Boolean =
        !getSystemService(PowerManager::class.java).isInteractive ||
            getSystemService(KeyguardManager::class.java).isKeyguardLocked

    private fun updateScreen() {
        val display = getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
        val mode = display.mode
        val sideways = display.rotation % 2 == 1
        tracker?.setScreen(
            if (sideways) mode.physicalHeight else mode.physicalWidth,
            if (sideways) mode.physicalWidth else mode.physicalHeight,
            display.rotation,
        )
    }

    private fun updateCamera() {
        val tracker = tracker ?: return
        if (locked || userPaused) {
            stopCamera(tracker)
        } else if (!cameraReady && Tracker.state != State.STARTING) {
            Tracker.setState(State.STARTING)
            synchronized(deliveryLock) { delivering = true }
            tracker.start()
        }
        updateState()
    }

    private fun stopCamera(tracker: HandTracker) {
        cameraReady = false
        synchronized(deliveryLock) { delivering = false }
        tracker.stop()
        Tracker.control?.onTrackingStopped()
    }

    private fun updateState() {
        val state = when {
            tracker == null -> return
            locked -> State.LOCKED
            userPaused -> State.CAMERA_OFF
            !cameraReady -> State.STARTING
            gesturePaused -> State.PAUSED
            else -> State.RUNNING
        }
        val changed = Tracker.state != state
        Tracker.setState(state)
        if (changed) showNotification()
    }

    private fun showNotification() =
        getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, notification())

    override fun onCameraReady() {
        cameraReady = true
        updateState()
    }

    override fun onCameraError(message: String) {
        main.post {
            stopCamera(tracker ?: return@post)
            Tracker.setState(State.ERROR, message)
            showNotification()
        }
    }

    override fun onFrame(frame: FloatBuffer, sensorNs: Long) {
        val paused = frame.get(Frame.PAUSED) != 0f
        if (paused != gesturePaused) {
            gesturePaused = paused
            main.post(::updateState)
        }
        // Practising the pause gesture must not end the practice.
        if (paused && LandmarkFeed.isPractice) tracker?.setPaused(false)
        synchronized(deliveryLock) {
            if (!delivering) return
            Tracker.control?.onFrame(frame, sensorNs)
        }
        LandmarkFeed.onFrame(frame)
    }

    override fun onDestroy() {
        if (tracker != null) {
            unregisterReceiver(screenReceiver)
            getSystemService(DisplayManager::class.java).unregisterDisplayListener(displayListener)
        }
        tracker?.let {
            stopCamera(it)
            it.close()
        }
        tracker = null
        Tracker.service = null
        if (Tracker.state != State.ERROR) Tracker.setState(State.STOPPED)
        super.onDestroy()
    }

    private fun createChannel() {
        val channel = NotificationChannel(
            CHANNEL,
            getString(R.string.channel_tracking),
            NotificationManager.IMPORTANCE_LOW,
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    private fun notification(): Notification {
        val off = Tracker.state == State.CAMERA_OFF
        val text = when (Tracker.state) {
            State.CAMERA_OFF -> R.string.notification_camera_off
            State.PAUSED -> R.string.notification_paused
            State.LOCKED -> R.string.notification_locked
            State.ERROR -> R.string.notification_error
            else -> R.string.notification_running
        }
        val open = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val toggle = if (off) {
            NotificationCompat.Action(0, getString(R.string.action_resume), action(ACTION_RESUME))
        } else {
            NotificationCompat.Action(0, getString(R.string.action_pause), action(ACTION_PAUSE))
        }
        return NotificationCompat.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setColor(getColor(R.color.accent))
            .setContentTitle(getString(R.string.app_name))
            .setContentText(getString(text))
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .addAction(toggle)
            .addAction(0, getString(R.string.action_stop), action(ACTION_STOP))
            .build()
    }

    private fun action(name: String): PendingIntent = PendingIntent.getService(
        this,
        name.hashCode(),
        Intent(this, TrackingService::class.java).setAction(name),
        PendingIntent.FLAG_IMMUTABLE,
    )

    companion object {
        private const val TAG = "TrackingService"
        private const val CHANNEL = "tracking"
        private const val NOTIFICATION_ID = 1
        private const val ACTION_STOP = "com.tecnolegend.tecnohandtracker.STOP"
        private const val ACTION_PAUSE = "com.tecnolegend.tecnohandtracker.PAUSE"
        private const val ACTION_RESUME = "com.tecnolegend.tecnohandtracker.RESUME"

        fun hasCameraPermission(context: Context): Boolean =
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED

        /** Call only while an activity is visible. */
        fun start(context: Context) {
            ContextCompat.startForegroundService(context, Intent(context, TrackingService::class.java))
        }
    }
}
