package com.tecnolegend.tecnohandtracker;

/** Calls from the tracking process to the screens. */
oneway interface ICoreListener {
    /** Built by Tracker.statusJson(). */
    void onStatus(String json);
    void onSettings(String json);
    /** Laid out as in Frame. */
    void onFrame(in float[] frame);
}
