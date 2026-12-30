package com.tecnolegend.tecnohandtracker

import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.min

/**
 * Fills the gaps between camera pictures. The camera gives about 30 positions per second and the
 * screen shows up to 120, so in between the cursor carries on at its last speed.
 *
 * The cursor hangs on a spring that travels along with the hand: it only pulls back what differs
 * from the expected way. Pulling against a standstill, as before 0.4.5, made the speed pulse with every
 * picture. When the hand slows down that is believed at once and even exaggerated, or the cursor would
 * shoot past the target and come back.
 */
class Glide {
    var x = 0f
        private set
    var y = 0f
        private set

    /** Seconds the cursor runs ahead, to make up for part of the delay of camera and detection. */
    var lead = leadFor(0.5f)

    private var known = false
    private var fromX = 0f
    private var fromY = 0f

    /** Expected speed of the hand in pixels per second, and what the last two pictures said. */
    private var speedX = 0f
    private var speedY = 0f
    private var measuredX = 0f
    private var measuredY = 0f
    private var sampleNs = 0L

    /** When the last picture would have arrived without the usual unevenness. */
    private var arrivedNs = 0L
    private var delayNs = 0L
    private var shownNs = 0L
    private var interval = USUAL
    private var softness = SOFT

    /** Speed of the shown cursor in pixels per second. */
    private var moveX = 0f
    private var moveY = 0f

    fun reset() {
        known = false
    }

    /** A position in pixels, measured at [sensorNs]. [nowNs] is on the clock of [advance]. */
    fun sample(newX: Float, newY: Float, sensorNs: Long, nowNs: Long, density: Float) {
        val gapNs = sensorNs - sampleNs
        if (known && gapNs <= 0 && gapNs > -MAX_GAP_NS) {
            // The detector corrects the picture that was followed last.
            fromX = newX
            fromY = newY
            return
        }
        val delay = nowNs - sensorNs
        if (!known || gapNs <= 0 || gapNs > MAX_GAP_NS) {
            if (!known) {
                x = newX
                y = newY
                moveX = 0f
                moveY = 0f
                shownNs = nowNs
            }
            speedX = 0f
            speedY = 0f
            measuredX = 0f
            measuredY = 0f
            softness = SOFT
            delayNs = delay
            known = true
        } else {
            // A picture that comes early shows the true delay, one that comes late only a hiccup.
            delayNs += ((delay - delayNs) * if (delay > delayNs) 0.05 else 0.2).toLong()
            val gap = gapNs / 1e9f
            interval += (gap - interval) * 0.2f
            val nowX = (newX - fromX) / gap
            val nowY = (newY - fromY) / gap
            var nextX = expected(nowX, measuredX)
            var nextY = expected(nowY, measuredY)
            measuredX = nowX
            measuredY = nowY
            // Hardly moving: that is trembling, and carrying it on would amplify it.
            val slow = hypot(nextX, nextY) / (SURE_SPEED_DP * density)
            val sure = min(1f, slow * slow)
            nextX *= sure
            nextY *= sure
            val before = hypot(speedX, speedY)
            val left = if (before < 1f) 0f else hypot(nextX, nextY) / before
            // Only what is much slower than expected is a hand that brakes, the rest is noise.
            val braking = ((0.8f - left) / 0.3f).coerceIn(0f, 1f)
            val trust = TRUST + (1 - TRUST) * braking
            speedX += (nextX - speedX) * trust
            speedY += (nextY - speedY) * trust
            softness = SOFT + (SOFT_BRAKING - SOFT) * braking
        }
        fromX = newX
        fromY = newY
        sampleNs = sensorNs
        arrivedNs = min(nowNs, sensorNs + delayNs)
    }

    /** The speed to expect next: lower by twice what was just lost, or higher by part of the gain. */
    private fun expected(now: Float, before: Float): Float {
        val change = now - before
        val next = now + change * if (now * change < 0f) LOSES_ON else GAINS_ON
        return if (now * next <= 0f) 0f else next
    }

    /** Moves to where the cursor belongs at [nowNs]. Returns false once it has come to rest. */
    fun advance(nowNs: Long): Boolean {
        if (!known) return false
        val age = (nowNs - arrivedNs).coerceAtLeast(0) / 1e9f
        // The rarer the pictures, the softer, or it would jump, stop and jump again.
        val pace = (interval / USUAL).coerceIn(LEAST_PACE, MOST_PACE)
        val hold = HOLD * pace
        val ahead = min(age, hold) + lead
        val along = if (age < hold) 1f else 0f
        val vx = speedX * along
        val vy = speedY * along
        val dt = (nowNs - shownNs).coerceAtLeast(0) / 1e9f
        shownNs = nowNs
        // Critically damped, so it does not swing, solved exactly for any time step.
        val stiff = 1f / (softness * pace)
        val fade = exp(-stiff * dt)
        val targetX = fromX + speedX * ahead
        val targetY = fromY + speedY * ahead
        val awayX = x - targetX + vx * dt
        val awayY = y - targetY + vy * dt
        val slipX = moveX - vx
        val slipY = moveY - vy
        val pullX = slipX + stiff * awayX
        val pullY = slipY + stiff * awayY
        x = targetX + (awayX + pullX * dt) * fade
        y = targetY + (awayY + pullY * dt) * fade
        moveX = vx + (slipX - stiff * pullX * dt) * fade
        moveY = vy + (slipY - stiff * pullY * dt) * fade
        return nowNs - arrivedNs < MAX_GAP_NS
    }

    companion object {
        /**
         * Simulated with 50 ms of detection: 5 ms leave a delay of 56 ms and shoot 6 px past, 25 ms 40 and 8,
         * 45 ms 26 and 10. [share] is the setting, 0 to 1.
         */
        fun leadFor(share: Float) = 0.005f + 0.04f * share

        // Found by a search over simulated hands with uneven and missing pictures. Times in seconds.
        private const val MAX_GAP_NS = 300_000_000L
        private const val USUAL = 0.0333f
        private const val LEAST_PACE = 0.5f
        private const val MOST_PACE = 3f

        /** How long the cursor goes on without a new picture. */
        private const val HOLD = 0.044f
        private const val SOFT = 0.019f
        private const val SOFT_BRAKING = 0.012f
        private const val TRUST = 0.7f
        private const val LOSES_ON = 2.1f
        private const val GAINS_ON = 0.4f
        private const val SURE_SPEED_DP = 60f
    }
}
