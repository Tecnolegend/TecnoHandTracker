package com.tecnolegend.tecnohandtracker

import android.Manifest
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Process
import android.os.RemoteException
import android.provider.Settings
import android.util.Log
import android.view.KeyEvent
import android.view.View
import android.view.WindowManager
import androidx.activity.SystemBarStyle
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.Keep
import androidx.core.view.WindowInsetsCompat
import com.google.androidgamesdk.GameActivity

/**
 * Hosts the egui screens. Runs in its own process (":ui") because winit allows one event loop per
 * process and never ends it, so every new activity needs a new process.
 */
class MainActivity : GameActivity() {
    private var core: ICoreService? = null
    private var practice = false
    private var practiseHolds = true
    private var askedForCamera = false
    private var askedForNotifications = false

    private val listener = object : ICoreListener.Stub() {
        override fun onStatus(json: String) = NativeUi.setStatus(json)
        override fun onSettings(json: String) = NativeUi.setSettings(json)
        override fun onFrame(frame: FloatArray) = NativeUi.setFrame(frame)
    }

    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            core = ICoreService.Stub.asInterface(binder)
            callCore {
                register(listener)
                NativeUi.setCoreVersion(coreVersion())
            }
        }

        override fun onServiceDisconnected(name: ComponentName) {
            core = null
            NativeUi.setCoreVersion("")
        }
    }

    private val permissionRequest =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { reportPermissions() }

    override fun onCreate(savedInstanceState: Bundle?) {
        // Reopened before Android closed the last one: egui cannot start twice in one process, and
        // the app would hang on a black screen.
        if (processUsed) RestartActivity.restart(this)
        processUsed = true
        val bars = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(savedInstanceState)
        onBackPressedDispatcher.addCallback(this) { if (!NativeUi.goBack()) moveTaskToBack(true) }
        bindService(Intent(this, CoreService::class.java), connection, Context.BIND_AUTO_CREATE)
    }

    override fun onResume() {
        super.onResume()
        reportPermissions()
        if (practice) callCore { setPractice(true, practiseHolds) }
    }

    override fun onPause() {
        // Gestures must work normally as soon as another app is in front.
        if (practice) callCore { setPractice(false, true) }
        super.onPause()
    }

    /**
     * winit swallows the Back key, so it has to be taken out before it gets there. It goes to the
     * same callbacks as the back gesture, which never arrives as a key on newer versions.
     */
    @SuppressLint("GestureBackNavigation")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode != KeyEvent.KEYCODE_BACK) return super.dispatchKeyEvent(event)
        if (event.action == KeyEvent.ACTION_UP && !event.isCanceled) onBackPressedDispatcher.onBackPressed()
        return true
    }

    override fun onApplyWindowInsets(view: View, insets: WindowInsetsCompat): WindowInsetsCompat {
        val safe = insets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
        )
        NativeUi.setInsets(safe.left, safe.top, safe.right, safe.bottom)
        return super.onApplyWindowInsets(view, insets)
    }

    /** Called from Rust, on its own thread. The names are in `rust/ui/src/state.rs`. */
    @Keep
    fun onUiCommand(name: String, argument: String) = runOnUiThread {
        when (name) {
            "start" -> TrackingService.start(this)
            "stop" -> callCore { stopTracking() }
            "pause" -> callCore { setPaused(true) }
            "resume" -> callCore { setPaused(false) }
            "benchmark_on" -> {
                // The screen's own power use is part of both measurements, so it has to stay on.
                window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                callCore { benchmark(true) }
            }
            "benchmark_off" -> {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                callCore { benchmark(false) }
            }
            "save_settings" -> callCore { saveSettings(argument) }
            "practice_on", "calibrate_on" -> {
                practice = true
                practiseHolds = name == "practice_on"
                val holds = practiseHolds
                callCore { setPractice(true, holds) }
            }
            "practice_off" -> {
                practice = false
                callCore { setPractice(false, true) }
            }
            "ask_camera" -> {
                askFor(Manifest.permission.CAMERA, askedForCamera)
                askedForCamera = true
            }
            "ask_notifications" -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                askFor(Manifest.permission.POST_NOTIFICATIONS, askedForNotifications)
                askedForNotifications = true
            }
            "open_accessibility" -> open(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
            "open_app_info" -> openAppInfo()
            else -> Log.e(TAG, "Unknown command $name")
        }
    }

    /** Android stops showing the question after two refusals. Then only its settings page helps. */
    private fun askFor(permission: String, askedBefore: Boolean) {
        if (askedBefore && !shouldShowRequestPermissionRationale(permission)) openAppInfo()
        else permissionRequest.launch(permission)
    }

    private fun openAppInfo() = open(
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)),
    )

    private fun open(intent: Intent) {
        try {
            startActivity(intent)
        } catch (e: ActivityNotFoundException) {
            Log.e(TAG, "This phone has no such settings page", e)
        }
    }

    private fun reportPermissions() {
        val notifications = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        NativeUi.setPermissions(TrackingService.hasCameraPermission(this), notifications, controlEnabled())
    }

    private fun controlEnabled(): Boolean {
        val enabled = Settings.Secure.getString(
            contentResolver,
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES,
        ).orEmpty()
        val own = ComponentName(this, ControlService::class.java)
        return enabled.split(':').any { ComponentName.unflattenFromString(it) == own }
    }

    private inline fun callCore(work: ICoreService.() -> Unit) {
        try {
            core?.work()
        } catch (e: RemoteException) {
            Log.w(TAG, "The tracking process went away", e)
        }
    }

    override fun onDestroy() {
        callCore { unregister(listener) }
        unbindService(connection)
        // Not at once: Android gives an app that is opened again right now to this process, and
        // drops the new screen if the process dies on the way. [onCreate] replaces it then.
        Handler(Looper.getMainLooper()).postDelayed({ Process.killProcess(Process.myPid()) }, LINGER)
        super.onDestroy()
    }

    /**
     * Does nothing. GameActivity would wait here for the event loop to end, which never happens, and
     * the app would stop responding.
     */
    override fun terminateNativeCode(handle: Long) = Unit

    private companion object {
        const val TAG = "MainActivity"

        /** Nobody opens an app this long after closing it, at the very same moment. */
        const val LINGER = 10_000L
        var processUsed = false

        init {
            // GameActivity needs the library before onCreate.
            NativeUi.load()
        }
    }
}
