package com.tecnolegend.tecnohandtracker;

/** Private link between the screens (:ui process) and the tracking process. */
interface ICoreService {
    String coreVersion();
    int pid();
}
