package com.tecnolegend.tecnohandtracker

import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** A 30 fps camera, detection that takes 50 ms, and a 120 Hz screen. */
@RunWith(AndroidJUnit4::class)
class GlideTest {
    private val steps = ArrayList<Float>()

    private fun play(seconds: Double, hand: (Double) -> Float): Glide {
        val glide = Glide()
        var picture = 0
        var last = Float.NaN
        for (refresh in 0 until (seconds * 120).toInt()) {
            val now = refresh / 120.0
            while (picture / 30.0 + 0.05 <= now) {
                val taken = picture / 30.0
                glide.sample(hand(taken), 0f, ns(taken) + 1, ns(taken + 0.05), 3f)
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

    @Test
    fun stopsWhereTheHandStops() {
        val glide = play(2.0) { t -> if (t < 0.5) (300 - 300 * cos(PI * t / 0.5)).toFloat() else 600f }
        assertEquals(600f, glide.x, 0.5f)
        assertTrue(steps.takeLast(60).all { abs(it) < 0.1f })
        // It must not shoot past and come back.
        assertTrue("${steps.min()}", steps.min() > -0.75f)
    }
}
