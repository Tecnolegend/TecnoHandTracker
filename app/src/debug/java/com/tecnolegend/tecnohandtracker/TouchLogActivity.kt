package com.tecnolegend.tecnohandtracker

import android.annotation.SuppressLint
import android.os.Bundle
import android.view.View
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import java.util.concurrent.CopyOnWriteArrayList

/** Records the touches it gets. Only in debug builds, for ControlTest. */
class TouchLogActivity : ComponentActivity() {
    class Touch(val action: Int, val x: Float, val y: Float, val time: Long)

    val touches = CopyOnWriteArrayList<Touch>()

    @Volatile var clicks = 0
    @Volatile var longClicks = 0
    @Volatile var backs = 0

    @SuppressLint("ClickableViewAccessibility") // Only listens; clicks are handled as usual.
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val view = View(this)
        view.setOnClickListener { clicks++ }
        view.setOnLongClickListener { longClicks++; true }
        view.setOnTouchListener { _, event ->
            touches += Touch(event.actionMasked, event.rawX, event.rawY, event.eventTime)
            false
        }
        setContentView(view)
        onBackPressedDispatcher.addCallback(this) { backs++ }
    }
}
