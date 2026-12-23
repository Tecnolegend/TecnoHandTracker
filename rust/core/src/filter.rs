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
}

const SPEED_CUTOFF: f32 = 1.0;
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
                let cutoff = self.min_cutoff + self.beta * speed.length();
                State {
                    value: prev.value.lerp(value, alpha(cutoff, dt)),
                    speed,
                    time,
                }
            }
            _ => State {
                value,
                speed: Vec2::default(),
                time,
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
}
