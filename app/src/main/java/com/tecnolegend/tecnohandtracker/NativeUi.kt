package com.tecnolegend.tecnohandtracker

/** Rust screens. Only used in the :ui process. */
object NativeUi {
    init {
        System.loadLibrary("tht_ui")
    }

    /** Touching this object loads the library. */
    fun load() = Unit

    /** Sizes in physical pixels. */
    @JvmStatic
    external fun setInsets(left: Int, top: Int, right: Int, bottom: Int)

    @JvmStatic
    external fun setCoreStatus(version: String, pid: Int)

    @JvmStatic
    external fun clearCoreStatus()
}
