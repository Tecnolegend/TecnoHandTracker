//! One Euro filter: steady when the hand is still, quick when it moves.
//! Casiez, Roussel, Vogel, "1€ Filter", CHI 2012.

use crate::Vec2;

#[derive(Clone, Debug)]
pub struct OneEuro {
    min_cutoff: f32,
    beta: f32,
    state: Option<State>,
}

#[derive(Clone, Copy, Debug)]
struct State {
    value: Vec2,
    speed: Vec2,
    time: f64,
    /// The last two values as they came in.
    raw: [Vec2; 2],
    /// How much the values shake, measured as the change of their speed from one to the next.
    shake: f32,
}

const SPEED_CUTOFF: f32 = 3.0;
/// How quickly the measured shaking follows, in seconds.
const SHAKE_MEMORY: f32 = 0.4;
/// This much of the measured speed is only shaking.
const SHAKE_SPEED: f32 = 0.55;
/// Movement lets this much less through across its direction than along it.
const ACROSS: f32 = 0.3;
/// Longer gaps mean the hand was lost, so old values say nothing.
const MAX_GAP: f64 = 0.5;

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let r = std::f32::consts::TAU * cutoff * dt;
    r / (r + 1.0)
}

impl OneEuro {
    /// `min_cutoff` in Hz: lower is steadier. `beta`: higher follows fast movement better.
    pub fn new(min_cutoff: f32, beta: f32) -> Self {
        Self {
            min_cutoff,
            beta,
            state: None,
        }
    }

    pub fn configure(&mut self, min_cutoff: f32, beta: f32) {
        self.min_cutoff = min_cutoff;
        self.beta = beta;
    }

    pub fn reset(&mut self) {
        self.state = None;
    }

    /// `time` in seconds.
    pub fn filter(&mut self, value: Vec2, time: f64) -> Vec2 {
        let next = match self.state {
            Some(prev) if time <= prev.time => return prev.value,
            Some(prev) if time - prev.time < MAX_GAP => {
                let dt = (time - prev.time) as f32;
                let raw_speed = (value - prev.value) * (1.0 / dt);
                let speed = prev.speed.lerp(raw_speed, alpha(SPEED_CUTOFF, dt));
                // In poor light the points shake, which must not pass for movement.
                let jerk = (value - prev.raw[0]) - (prev.raw[0] - prev.raw[1]);
                let k = 1.0 - (-dt / SHAKE_MEMORY).exp();
                let shake = prev.shake + (jerk.length() - prev.shake) * k;
                let moving = (speed.length() - shake * SHAKE_SPEED / dt).max(0.0);
                // A hand that is on its way goes on in its direction. What is across it is mostly
                // shaking, so only the way along has to come without delay.
                let away = value - prev.value;
                let long = speed.length().max(1e-6);
                let way = speed * (1.0 / long);
                let along = way * (away.x * way.x + away.y * way.y);
                let across = away - along;
                let share = |beta: f32| alpha(self.min_cutoff + beta * moving, dt);
                let step = along * share(self.beta) + across * share(self.beta * ACROSS);
                State {
                    value: prev.value + step,
                    speed,
                    time,
                    raw: [value, prev.raw[0]],
                    shake,
                }
            }
            _ => State {
                value,
                speed: Vec2::default(),
                time,
                raw: [value; 2],
                shake: 0.0,
            },
        };
        self.state = Some(next);
        next.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 30.0;

    #[test]
    fn still_hand_jitter_is_strongly_reduced() {
        let mut f = OneEuro::new(1.0, 4.0);
        let mut worst: f32 = 0.0;
        for i in 0..90 {
            let noise = if i % 2 == 0 { 0.004 } else { -0.004 };
            let out = f.filter(Vec2::new(0.5 + noise, 0.5), i as f64 * DT);
            if i > 30 {
                worst = worst.max((out.x - 0.5).abs());
            }
        }
        assert!(worst < 0.0013, "jitter {worst}");
    }

    #[test]
    fn fast_movement_lags_less_than_two_frames() {
        let mut f = OneEuro::new(1.0, 4.0);
        let per_frame = 0.03;
        let mut lag = 0.0;
        for i in 0..30 {
            let x = i as f32 * per_frame;
            lag = x - f.filter(Vec2::new(x, 0.0), i as f64 * DT).x;
        }
        assert!(lag / per_frame < 2.0, "lag {} frames", lag / per_frame);
    }

    #[test]
    fn a_long_gap_starts_fresh_and_time_never_runs_backwards() {
        let mut f = OneEuro::new(1.0, 1.0);
        f.filter(Vec2::new(0.0, 0.0), 0.0);
        assert_eq!(f.filter(Vec2::new(1.0, 1.0), 2.0), Vec2::new(1.0, 1.0));
        assert_eq!(f.filter(Vec2::new(5.0, 5.0), 1.0), Vec2::new(1.0, 1.0));
    }

    #[test]
    fn a_moving_hand_does_not_wobble_sideways() {
        let mut f = OneEuro::new(1.0, 30.0);
        let (mut wobble, mut noise) = (0.0, 0.0);
        let mut last = [0.0; 2];
        for i in 0..60 {
            let side = if i % 2 == 0 { 0.004 } else { -0.004 };
            let time = f64::from(i) * DT;
            let x = i as f32 * 0.03;
            let out = f.filter(Vec2::new(x, side), time);
            if i > 20 {
                wobble += (out.y - 2.0 * last[0] + last[1]).abs();
                noise += 0.016;
                assert!(x - out.x < 0.012, "late along the way: {}", x - out.x);
            }
            last = [out.y, last[0]];
        }
        assert!(wobble < noise * 0.6, "{wobble} of {noise}");
    }

    /// Shaking as in poor light, and the values the app uses. Prints what the numbers below are from.
    #[test]
    fn shaking_points_are_calmed_without_slowing_real_movement() {
        let mut seed = 7u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.02
        };
        for fps in [15.0, 30.0] {
            let mut f = OneEuro::new(1.0, 30.0);
            let (mut still, mut before) = (0.0, 0.0);
            for i in 0..300 {
                let out = f
                    .filter(Vec2::new(0.5 + noise(), 0.5), f64::from(i) / fps)
                    .x;
                if i > 30 {
                    still += (out - before).abs() / 269.0;
                }
                before = out;
            }
            // Then the hand crosses the screen in one second.
            let mut lag = 0.0;
            for i in 1..=(fps as i32) {
                let x = 0.5 + i as f32 / fps as f32;
                let time = (300 + i) as f64 / fps;
                lag = x - f.filter(Vec2::new(x + noise(), 0.5), time).x;
            }
            println!("{fps}: still {still:.5}, lag {:.0} ms", lag * 1000.0);
            assert!(still < 0.0018, "{fps}: {still}");
            assert!(lag < 0.05, "{fps}: {lag}");
        }
    }
}
