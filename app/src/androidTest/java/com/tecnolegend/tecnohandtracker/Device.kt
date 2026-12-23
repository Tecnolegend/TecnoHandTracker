package com.tecnolegend.tecnohandtracker

import android.app.ActivityManager
import android.app.UiAutomation
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Build
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Configurator
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.File
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail

/** Shared helpers. The screens run in ":ui", so they are only reachable through accessibility. */
class Device {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    val context: Context = instrumentation.targetContext
    val packageName: String = context.packageName
    val ui: UiDevice

    init {
        // Otherwise the test framework switches our own accessibility service off.
        Configurator.getInstance().uiAutomationFlags =
            UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES
        ui = UiDevice.getInstance(instrumentation)
    }

    fun shell(command: String): String = ui.executeShellCommand(command).trim()

    /** Starts the app at the given point, as if used before. */
    fun open() {
        val intent = context.packageManager.getLaunchIntentForPackage(packageName)!!
        context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun setSettings(json: String) = instrumentation.runOnMainSync {
        Tracker.saveSettings(context, json)
    }

    fun instrument(action: () -> Unit) = instrumentation.runOnMainSync(action)

    fun grantPermissions() {
        shell("pm grant $packageName android.permission.CAMERA")
        if (Build.VERSION.SDK_INT >= 33) {
            shell("pm grant $packageName android.permission.POST_NOTIFICATIONS")
        }
    }

    fun setControlService(enabled: Boolean) {
        // Android does not restart a service that crashed before until it was switched off once.
        if (enabled) shell("settings delete secure enabled_accessibility_services")
        val name = "$packageName/${ControlService::class.java.name}"
        if (enabled) {
            shell("settings put secure enabled_accessibility_services $name")
            shell("settings put secure accessibility_enabled 1")
        } else {
            shell("settings delete secure enabled_accessibility_services")
        }
        waitUntil("Service enabled=$enabled") { (Tracker.control != null) == enabled }
    }

    /** Same effect as swiping the app away in Recents. */
    fun closeTasks() {
        context.getSystemService(ActivityManager::class.java).appTasks.forEach { it.finishAndRemoveTask() }
    }

    fun assertGone() =
        assertTrue("The app is still in front", ui.wait(Until.gone(By.pkg(packageName).depth(0)), TIMEOUT))

    /** egui exposes labels as descriptions too. */
    fun text(text: String) = find("text $text", By.pkg(packageName).descStartsWith(text))

    /** Buttons and switches expose their name as a description. */
    fun control(name: String) = find("control $name", By.pkg(packageName).desc(name))

    /** Scrolls first when needed: a click on something behind the navigation bar would hit that bar. */
    fun press(name: String) {
        repeat(5) {
            val button = control(name)
            if (button.visibleBounds.bottom < ui.displayHeight * 0.9) return button.click()
            val x = ui.displayWidth / 2
            ui.swipe(x, ui.displayHeight * 7 / 10, x, ui.displayHeight * 4 / 10, 20)
            ui.waitForIdle()
        }
        fail("$name cannot be scrolled into view")
    }

    private fun find(what: String, selector: androidx.test.uiautomator.BySelector): UiObject2 {
        val node = ui.wait(Until.findObject(selector), TIMEOUT)
        if (node == null) {
            screenshot("missing-${what.filter(Char::isLetterOrDigit)}")
            File(outputDir(), "window.xml").outputStream().use { ui.dumpWindowHierarchy(it) }
        }
        assertNotNull("$what is not on screen or not exposed to accessibility", node)
        return node
    }

    fun waitUntil(what: String, condition: () -> Boolean) {
        val end = System.currentTimeMillis() + TIMEOUT
        while (!condition()) {
            assertTrue("Timed out: $what", System.currentTimeMillis() < end)
            Thread.sleep(50)
        }
    }

    fun screenshot(name: String) {
        ui.takeScreenshot(File(outputDir(), "$name-api${Build.VERSION.SDK_INT}.png"))
    }

    /** Share of the screen in the accent red, in percent. The cursor alone stays below 0.3. */
    fun redShare(): Float {
        val shot = instrumentation.getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES)
            .takeScreenshot() ?: return 0f
        val image = shot.copy(Bitmap.Config.ARGB_8888, false)
        val pixels = IntArray(image.width * image.height)
        image.getPixels(pixels, 0, image.width, 0, 0, image.width, image.height)
        return pixels.count { Color.red(it) > 110 && Color.green(it) < 60 && Color.blue(it) < 60 } * 100f / pixels.size
    }

    private fun outputDir(): File = File(context.filesDir, "test").apply { mkdirs() }

    companion object {
        const val TIMEOUT = 60_000L // Software-rendered emulators are slow.
    }
}
