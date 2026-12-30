package com.tecnolegend.tecnohandtracker

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Process
import android.os.SystemClock
import java.io.File

/**
 * Opens [MainActivity] in a fresh process. Invisible, and runs in the tracking process, because the
 * process of the screens has to end first.
 */
class RestartActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val old = intent.getIntExtra(OLD_PROCESS, 0)
        if (old != 0) {
            Process.killProcess(old)
            // Android drops a screen it gives to a process that is ending.
            val patience = SystemClock.uptimeMillis() + PATIENCE
            while (File("/proc/$old").exists() && SystemClock.uptimeMillis() < patience) SystemClock.sleep(5)
        }
        startActivity(
            Intent(this, MainActivity::class.java)
                .setAction(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK),
        )
        finish()
    }

    companion object {
        private const val OLD_PROCESS = "old_process"
        private const val PATIENCE = 500L

        /** Ends the calling process, so this never returns. */
        fun restart(context: Context): Nothing {
            context.startActivity(
                Intent(context, RestartActivity::class.java)
                    .putExtra(OLD_PROCESS, Process.myPid())
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            Process.killProcess(Process.myPid())
            throw IllegalStateException("The process is gone")
        }
    }
}
