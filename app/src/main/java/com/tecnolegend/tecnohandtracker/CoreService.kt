package com.tecnolegend.tecnohandtracker

import android.app.Service
import android.content.Intent
import android.os.IBinder
import android.os.Process

/** Lets the screens talk to the tracking process. Not exported. */
class CoreService : Service() {
    private val binder = object : ICoreService.Stub() {
        override fun coreVersion(): String = NativeCore.version()

        override fun pid(): Int = Process.myPid()
    }

    override fun onBind(intent: Intent): IBinder = binder
}
