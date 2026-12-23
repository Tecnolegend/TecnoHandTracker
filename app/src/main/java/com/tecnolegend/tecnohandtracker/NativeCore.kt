package com.tecnolegend.tecnohandtracker

/** Rust tracking core. Only used in the main process. */
object NativeCore {
    init {
        System.loadLibrary("tht_core")
    }

    @JvmStatic
    external fun version(): String
}
