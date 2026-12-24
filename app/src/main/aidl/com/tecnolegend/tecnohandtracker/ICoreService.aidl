package com.tecnolegend.tecnohandtracker;

import com.tecnolegend.tecnohandtracker.ICoreListener;

/** Private link between the screens (:ui process) and the tracking process. */
interface ICoreService {
    String coreVersion();
    /** Reports status and settings at once and then on every change. */
    void register(ICoreListener listener);
    void unregister(ICoreListener listener);
    /**
     * While on, gestures are only reported to the listener and do not control the phone.
     * Without holds, a shape that is held means nothing.
     */
    void setPractice(boolean enabled, boolean holds);
    void saveSettings(String json);
    void setPaused(boolean paused);
    void stopTracking();
    /** Stops tracking first. The result is part of the status. False ends it. */
    void benchmark(boolean on);
}
