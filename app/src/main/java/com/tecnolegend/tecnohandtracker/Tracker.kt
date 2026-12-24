package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.os.Handler
import android.os.Looper
import org.json.JSONObject

/** Shared state of the main process: what tracking does right now. Main thread only. */
object Tracker {
    enum class State {
        STOPPED,
        STARTING,
        RUNNING,

        /** Paused by gesture. The camera stays on to see the gesture that resumes. */
        PAUSED,

        /** Paused from the notification or the app. The camera is off. */
        CAMERA_OFF,

        /** The screen is off or locked. The camera is off. */
        LOCKED,
        ERROR,
    }

    fun interface Observer {
        fun onChanged()
    }

    var state = State.STOPPED
        private set
    var error: String? = null
        private set

    /** Set while [TrackingService] runs. */
    var service: TrackingService? = null

    /** Set while the accessibility service is enabled. */
    var control: ControlService? = null
        set(value) {
            field = value
            notifyObservers()
        }

    private var benchmark: Benchmark? = null
    private var benchmarkProgress = 0f
    private var benchmarkText = ""

    /** Ends one that is still running. */
    fun benchmark(context: Context, on: Boolean) {
        stopBenchmark()
        if (on) {
            service?.stopTracking()
            benchmarkProgress = 0f
            benchmarkText = ""
            val main = Handler(Looper.getMainLooper())
            lateinit var started: Benchmark
            started = Benchmark(context.applicationContext) { progress, text ->
                main.post {
                    if (benchmark === started) {
                        benchmarkProgress = progress
                        benchmarkText = text
                        if (progress >= 1f) benchmark = null
                        notifyObservers()
                    }
                }
            }
            benchmark = started
            started.start()
        }
        notifyObservers()
    }

    /** The result of one that has ended stays. */
    private fun stopBenchmark() {
        val running = benchmark ?: return
        running.cancel()
        benchmark = null
        benchmarkText = ""
    }

    private var store: SettingsStore? = null
    private val observers = LinkedHashSet<Observer>()

    fun settings(context: Context): SettingsStore =
        store ?: SettingsStore(context.applicationContext).also { store = it }

    fun saveSettings(context: Context, json: String) {
        val settings = settings(context)
        settings.save(json)
        service?.onSettings(settings)
        control?.onSettings(settings)
        notifyObservers()
    }

    fun setState(state: State, error: String? = null) {
        // Both at once would measure nonsense and make the cursor slow.
        if (state == State.STARTING) stopBenchmark()
        if (this.state == state && this.error == error) return
        this.state = state
        this.error = error
        notifyObservers()
    }

    fun observe(observer: Observer) {
        observers += observer
    }

    fun stopObserving(observer: Observer) {
        observers -= observer
    }

    private fun notifyObservers() = observers.toList().forEach(Observer::onChanged)

    /** For the screens. Keys must match `rust/ui/src/state.rs`. */
    fun statusJson(): String {
        val json = JSONObject()
            .put("state", state.name.lowercase())
            .put("error", error ?: "")
            .put("accessibility", control != null)
            .put("benchmark", benchmarkText)
            .put("benchmark_progress", benchmarkProgress.toDouble())
            .put("benchmark_running", benchmark != null)
        service?.tracker?.let {
            val s = it.stats.summary()
            json.put("delegate", it.detectorName)
                .put("fps", s.fps.orZero())
                .put("inference_ms", s.inferenceMedian.orZero())
                .put("total_ms", s.totalMedian.orZero())
        }
        return json.toString()
    }

    // JSON has no NaN.
    private fun Float.orZero(): Double = if (isFinite()) toDouble() else 0.0
}
