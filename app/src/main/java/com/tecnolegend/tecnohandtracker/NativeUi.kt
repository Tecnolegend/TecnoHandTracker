package com.tecnolegend.tecnohandtracker

/** Rust screens. Only used in the :ui process. Commands come back through [MainActivity.onUiCommand]. */
object NativeUi {
    init {
        System.loadLibrary("tht_ui")
    }

    /** Touching this object loads the library. */
    fun load() = Unit

    /** Sizes in physical pixels. */
    @JvmStatic external fun setInsets(left: Int, top: Int, right: Int, bottom: Int)

    /** An empty version means the tracking process is not connected. */
    @JvmStatic external fun setCoreVersion(version: String)

    /** Built by [Tracker.statusJson]. */
    @JvmStatic external fun setStatus(json: String)

    @JvmStatic external fun setSettings(json: String)

    @JvmStatic external fun setPermissions(camera: Boolean, notifications: Boolean, accessibility: Boolean)

    /** Laid out as in [Frame]. */
    @JvmStatic external fun setFrame(frame: FloatArray)

    /** Returns false if the screens have nothing to go back to. */
    @JvmStatic external fun goBack(): Boolean
}
