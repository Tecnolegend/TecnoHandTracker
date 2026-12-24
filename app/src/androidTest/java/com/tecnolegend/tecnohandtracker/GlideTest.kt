package com.tecnolegend.tecnohandtracker

import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Detection that takes 50 ms, and a 120 Hz screen. */
@RunWith(AndroidJUnit4::class)
class GlideTest {
    private val steps = ArrayList<Float>()

    private fun play(
        seconds: Double,
        camera: Double = 30.0,
        late: (Int) -> Double = { 0.0 },
        hand: (Double) -> Float,
    ): Glide {
        val glide = Glide()
        var picture = 0
        var last = Float.NaN
        for (refresh in 0 until (seconds * 120).toInt()) {
            val now = refresh / 120.0
            while (picture / camera + 0.05 + late(picture) <= now) {
                val taken = picture / camera
                glide.sample(hand(taken), 0f, ns(taken) + 1, ns(taken + 0.05 + late(picture)), 3f)
                picture++
            }
            glide.advance(ns(now))
            if (picture > 0) {
                if (!last.isNaN()) steps += glide.x - last
                last = glide.x
            }
        }
        return glide
    }

    private fun ns(seconds: Double) = (seconds * 1e9).toLong()

    @Test
    fun movesOnEveryRefresh() {
        play(1.0) { (it * 600).toFloat() }
        val moving = steps.drop(24)
        assertTrue("$moving", moving.all { it > 2f && it < 8f }) // 5 px per refresh is ideal.
    }

    /** What the owner's phone does: about 12 positions per second. */
    @Test
    fun aSlowCameraDoesNotMakeItJumpAndStop() {
        play(2.0, camera = 12.0) { (it * 600).toFloat() }
        val moving = steps.drop(60)
        assertTrue("$moving", moving.all { it > 3f && it < 7f })
        steps.clear()
        // Speeding up and slowing down, a refresh never moves much more than the one before.
        play(3.0, camera = 12.0) { t -> (300 - 300 * cos(PI * t)).toFloat() }
        val jerk = steps.zipWithNext { a, b -> abs(b - a) }.max()
        assertTrue("$jerk", jerk < 3.5f) // 2.7 when written. Before the spring it was 12.
    }

    /** The owner's recording of 0.4.4: the speed of the cursor pulsed with every camera picture. */
    @Test
    fun picturesThatComeUnevenlyDoNotShow() {
        play(4.0, late = { it * 7 % 5 * 0.003 }) { t -> (300 - 300 * cos(PI * t)).toFloat() }
        val changes = steps.drop(40).zipWithNext { a, b -> abs(b - a) }
        assertTrue("${changes.average()}", changes.average() < 0.3) // 0.21 when written, 0.69 before 0.4.5.
    }

    @Test
    fun theDetectorThatSuitsThePhoneIsKept() {
        fun play(own: Float, compact: Float, gpu: Float, cpu: Float): Detector {
            val choice = DetectorChoice()
            val ms = Detector.entries.zip(listOf(own, compact, gpu, cpu)).toMap()
            for (i in 0 until 150) choice.add(ms.getValue(choice.current))
            assertTrue(choice.isDone)
            return choice.current
        }
        assertEquals(Detector.OWN, play(12f, 5f, 8f, 3f))
        assertEquals(Detector.GPU, play(70f, 60f, 15f, 24f))
        assertEquals(Detector.COMPACT, play(60f, 30f, 65f, 70f))
        assertEquals(Detector.OWN, play(40f, 35f, 60f, 45f))
    }

    @Test
    fun whatDoesNotWorkIsNotTriedAgain() {
        val choice = DetectorChoice()
        choice.failed()
        val used = LinkedHashSet<Detector>()
        for (i in 0 until 150) {
            used += choice.current
            choice.add(if (choice.current == Detector.GPU) 80f else 40f)
        }
        assertEquals(listOf(Detector.GPU, Detector.CPU), used.toList())
        assertEquals(Detector.CPU, choice.current)
        assertEquals(choice.current, Detector.parse("CPU"))
    }

    @Test
    fun stopsWhereTheHandStops() {
        val glide = play(2.0) { t -> if (t < 0.5) (300 - 300 * cos(PI * t / 0.5)).toFloat() else 600f }
        assertEquals(600f, glide.x, 0.5f)
        assertTrue(steps.takeLast(60).all { abs(it) < 0.1f })
        // It must not shoot past and come back.
        assertTrue("${steps.min()}", steps.min() > -0.75f)
    }
}
