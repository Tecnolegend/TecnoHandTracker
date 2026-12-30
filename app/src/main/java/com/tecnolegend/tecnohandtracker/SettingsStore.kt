package com.tecnolegend.tecnohandtracker

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import java.io.File
import java.io.IOException
import org.json.JSONObject

/**
 * The one owner of the settings file. Lives in the main process; the screens go through
 * [ICoreService]. Rust defines the format and corrects invalid values. Main thread only.
 */
class SettingsStore(context: Context) {
    private val file = AtomicFile(File(context.filesDir, "settings.json"))

    var json: String = NativeCore.sanitizeSettings(read())
        private set

    var values = Values(json)
        private set

    fun save(newJson: String) {
        val clean = NativeCore.sanitizeSettings(newJson)
        if (clean == json) return
        json = clean
        values = Values(clean)
        try {
            val stream = file.startWrite()
            try {
                stream.write(clean.toByteArray())
                file.finishWrite(stream)
            } catch (e: IOException) {
                file.failWrite(stream)
                throw e
            }
        } catch (e: IOException) {
            Log.e(TAG, "Settings could not be saved", e)
        }
    }

    private fun read(): String = try {
        file.readFully().decodeToString()
    } catch (_: IOException) {
        "" // First start, or unreadable: use defaults.
    }

    /** The part of the settings Kotlin needs. */
    class Values(json: String) {
        private val root = JSONObject(json)
        val transitions: String = root.getString("transitions")
        val reduceMotion = root.getBoolean("reduce_motion")
        val batterySaver = root.getBoolean("battery_saver")
        private val cursor = root.getJSONObject("cursor")
        val cursorShape: String = cursor.getString("shape")
        val cursorColor = 0xFF000000.toInt() or cursor.getInt("color")
        val cursorSize = cursor.getDouble("size").toFloat()
        val ahead = root.getDouble("ahead").toFloat()
        val autoAim = root.getBoolean("auto_aim")
        val showHud = root.getBoolean("show_hud")
        val showHand = root.getBoolean("show_hand")
        val onboarded = root.getBoolean("onboarded")
    }

    private companion object {
        const val TAG = "SettingsStore"
    }
}
