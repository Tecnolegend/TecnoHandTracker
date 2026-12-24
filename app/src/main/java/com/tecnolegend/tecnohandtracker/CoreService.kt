package com.tecnolegend.tecnohandtracker

import android.app.Service
import android.content.Intent
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.RemoteException

/** Lets the screens talk to the tracking process. Not exported. */
class CoreService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private var listener: ICoreListener? = null
    private val observer = Tracker.Observer(::report)

    /** Measurements change without a state change, so repeat while someone is watching. */
    private val refresh = object : Runnable {
        override fun run() {
            report()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    private val binder = object : ICoreService.Stub() {
        override fun coreVersion(): String = NativeCore.version()

        override fun register(newListener: ICoreListener) = onMain {
            listener = newListener
            Tracker.observe(observer)
            main.removeCallbacks(refresh)
            refresh.run()
        }

        override fun unregister(oldListener: ICoreListener) = onMain {
            if (listener?.asBinder() == oldListener.asBinder()) detach()
        }

        override fun setPractice(enabled: Boolean, holds: Boolean) = onMain {
            Tracker.service?.tracker?.setHolds(holds || !enabled)
            LandmarkFeed.target = if (enabled) listener else null
            if (enabled) Tracker.control?.releaseTouch()
        }

        override fun saveSettings(json: String) = onMain { Tracker.saveSettings(this@CoreService, json) }

        override fun setPaused(paused: Boolean) = onMain { Tracker.service?.setUserPaused(paused) }

        override fun stopTracking() = onMain { Tracker.service?.stopTracking() }

        override fun benchmark(on: Boolean) = onMain { Tracker.benchmark(this@CoreService, on) }
    }

    private fun onMain(work: () -> Unit) {
        main.post(work)
    }

    private fun report() {
        val target = listener ?: return
        try {
            target.onStatus(Tracker.statusJson())
            target.onSettings(Tracker.settings(this).json)
        } catch (_: RemoteException) {
            detach() // The screens were closed.
        }
    }

    private fun detach() {
        listener = null
        LandmarkFeed.target = null
        Tracker.stopObserving(observer)
        main.removeCallbacks(refresh)
    }

    override fun onBind(intent: Intent): IBinder = binder

    override fun onDestroy() {
        // Without the screens Android may stop this process or slow it down.
        Tracker.benchmark(this, false)
        detach()
        super.onDestroy()
    }

    private companion object {
        const val REFRESH_MS = 500L
    }
}
