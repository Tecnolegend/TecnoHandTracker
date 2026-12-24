package com.tecnolegend.tecnohandtracker

import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BenchmarkTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun aShortBenchmarkFindsTheHandAndTellsWhatItCosts() {
        val reports = ArrayList<Pair<Float, String>>()
        val detectors = listOf(Detector.OWN, Detector.COMPACT)
        val benchmark = Benchmark(context, detectors, 0..0, 3) { progress, text ->
            synchronized(reports) { reports += progress to text }
        }
        benchmark.start()
        benchmark.join()
        val (progress, text) = reports.last()
        Log.i("BenchmarkTest", text)
        assertEquals(1f, progress)
        assertTrue(text, detectors.all { "\n${it.label}\nSpeed: " in text })
        assertTrue(text, "Hand found: 100.0 %" in text)
        assertTrue(text, "Processor: " in text && "Battery: " in text)
        assertTrue(reports.zipWithNext().all { (a, b) -> a.first <= b.first })
    }

    @Test
    fun aCancelledBenchmarkEndsSoonAndSaysNoMore() {
        val seen = java.util.concurrent.CountDownLatch(3)
        var after = false
        var late = false
        val benchmark = Benchmark(context, listOf(Detector.OWN)) { _, _ ->
            if (after) late = true
            seen.countDown()
        }
        benchmark.start()
        seen.await()
        benchmark.cancel()
        after = true
        benchmark.join()
        assertFalse(late)
    }
}
