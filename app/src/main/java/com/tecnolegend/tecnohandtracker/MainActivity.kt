package com.tecnolegend.tecnohandtracker

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.graphics.Color
import android.os.Bundle
import android.os.IBinder
import android.os.Process
import android.os.RemoteException
import android.util.Log
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowInsetsCompat
import com.google.androidgamesdk.GameActivity

/**
 * Hosts the egui screens. Runs in its own process (":ui") because winit allows one event loop per
 * process and never ends it, so the process has to end together with the activity.
 */
class MainActivity : GameActivity() {
    private val coreConnection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            val core = ICoreService.Stub.asInterface(binder)
            try {
                NativeUi.setCoreStatus(core.coreVersion(), core.pid())
            } catch (e: RemoteException) {
                Log.w(TAG, "Core process went away while connecting", e)
            }
        }

        override fun onServiceDisconnected(name: ComponentName) = NativeUi.clearCoreStatus()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        val bars = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(savedInstanceState)
        onBackPressedDispatcher.addCallback(this) { moveTaskToBack(true) }
        bindService(Intent(this, CoreService::class.java), coreConnection, Context.BIND_AUTO_CREATE)
    }

    override fun onApplyWindowInsets(view: View, insets: WindowInsetsCompat): WindowInsetsCompat {
        val safe = insets.getInsets(
            WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
        )
        NativeUi.setInsets(safe.left, safe.top, safe.right, safe.bottom)
        return super.onApplyWindowInsets(view, insets)
    }

    override fun onDestroy() {
        // Must happen before super.onDestroy(): GameActivity waits there for the event loop to end,
        // which never happens, and the app would stop responding.
        unbindService(coreConnection)
        Process.killProcess(Process.myPid())
        super.onDestroy()
    }

    private companion object {
        const val TAG = "MainActivity"

        init {
            // GameActivity needs the library before onCreate.
            NativeUi.load()
        }
    }
}
