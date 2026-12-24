package com.tecnolegend.tecnohandtracker

import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.min

/**
 * Fills the gaps between camera pictures. The camera gives about 30 positions per second and the
 * screen shows up to 120, so in between the cursor carries on at its last speed. When the hand slows
 * down it brakes along with it, or it would shoot past the target and come back.
 */
class Glide {
    var x = 0f
        private set
    var y = 0f
        private set

    private var known = false
    private var fromX = 0f
    private var fromY = 0f
    private var speedX = 0f
    private var speedY = 0f
    private var lastSpeedX = 0f
    private var lastSpeedY = 0f
    private var sampleNs = 0L
    private var arrivedNs = 0L
    private var intervalNs = 0L
    private var shownNs = 0L

    fun reset() {
        known = false
    }

    /** A position in pixels, measured at [sensorNs]. [nowNs] is on the clock of [advance]. */
    fun sample(newX: Float, newY: Float, sensorNs: Long, nowNs: Long, density: Float) {
        val gap = sensorNs - sampleNs
        if (!known || gap <= 0 || gap > MAX_GAP_NS) {
            if (!known) {
                x = newX
                y = newY
                shownNs = nowNs
            }
            speedX = 0f
            speedY = 0f
            lastSpeedX = 0f
            lastSpeedY = 0f
            intervalNs = 0
            known = true
        } else {
            val measuredX = (newX - fromX) / gap
            val measuredY = (newY - fromY) / gap
            speedX = braked(measuredX, lastSpeedX)
            speedY = braked(measuredY, lastSpeedY)
            lastSpeedX = measuredX
            lastSpeedY = measuredY
            // Hardly moving: that is trembling, and carrying it on would amplify it.
            val slow = hypot(speedX, speedY) * 1e9f / (SURE_SPEED_DP * density)
            val trust = min(1f, slow * slow)
            speedX *= trust
            speedY *= trust
            intervalNs = gap
        }
        fromX = newX
        fromY = newY
        sampleNs = sensorNs
        arrivedNs = nowNs
    }

    /** The speed to expect next: lower by what was just lost, but never higher than measured. */
    private fun braked(now: Float, before: Float): Float {
        val next = 2 * now - before
        return when {
            now * next <= 0f -> 0f
            abs(next) < abs(now) -> next
            else -> now
        }
    }

    /** Moves to where the cursor belongs at [nowNs]. Returns false once it has come to rest. */
    fun advance(nowNs: Long): Boolean {
        if (!known) return false
        val ahead = min((nowNs - arrivedNs).coerceAtLeast(0), intervalNs * 9 / 10) + LEAD_NS
        val targetX = fromX + speedX * ahead
        val targetY = fromY + speedY * ahead
        val dt = (nowNs - shownNs).coerceAtLeast(0)
        shownNs = nowNs
        val k = 1f - exp(-dt / SETTLE_NS)
        x += (targetX - x) * k
        y += (targetY - y) * k
        return nowNs - arrivedNs < MAX_GAP_NS
    }

    private companion object {
        const val MAX_GAP_NS = 200_000_000L

        /** Makes up for part of the delay of camera and detection. More overshoots visibly. */
        const val LEAD_NS = 15_000_000L

        /** Hides the small corrections when a new position arrives. */
        const val SETTLE_NS = 18_000_000f
        const val SURE_SPEED_DP = 60f
    }
}
