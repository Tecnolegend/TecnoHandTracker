//! Turns an index finger that moves like on a mouse wheel into strokes that can repeat forever.

/// What the virtual finger on the screen should do. Distances are in palm lengths of finger
/// movement, never negative: only curling scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Still,
    /// A stroke begins.
    Start,
    /// Distance since the stroke began.
    Travel(f32),
    /// The stroke is over. Its speed per second lets the content roll on.
    End(f32),
}

/// Finger movement that starts a stroke. Trembling stays below half of this.
const START: f32 = 0.14;
/// Closing thumb and middle finger moves the index finger too. That is not a stroke.
const SETTLE: f64 = 0.12;
/// How quickly older positions are forgotten, so slow drift never becomes a stroke.
const MEMORY: f64 = 0.5;
/// A stroke ends when the finger turns back this far...
const TURNED: f32 = 0.05;
/// ...or slows down to this share of its top speed.
const SLOWED: f32 = 0.35;
const SPEED_MEMORY: f64 = 0.03;

#[derive(Clone, Copy, Debug)]
struct Stroke {
    from: f32,
    best: f32,
    speed: f32,
    top_speed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct WheelDetector {
    since: f64,
    time: f64,
    /// Distance between thumb and index fingertip.
    lift: f32,
    /// Highest recent position. The finger has to come back up before the next stroke.
    high: f32,
    stroke: Option<Stroke>,
}

impl WheelDetector {
    pub fn new(lift: f32, time: f64) -> Self {
        Self {
            since: time,
            time,
            lift,
            high: lift,
            stroke: None,
        }
    }

    pub fn update(&mut self, lift: f32, time: f64) -> Wheel {
        let dt = (time - self.time).max(1e-3);
        let speed = (self.lift - lift) / dt as f32;
        self.time = time;
        self.lift = lift;
        if time - self.since < SETTLE {
            self.high = lift;
            return Wheel::Still;
        }
        if let Some(stroke) = &mut self.stroke {
            let travel = stroke.from - lift;
            stroke.best = stroke.best.max(travel);
            let k = 1.0 - (-dt / SPEED_MEMORY).exp() as f32;
            stroke.speed += (speed - stroke.speed) * k;
            stroke.top_speed = stroke.top_speed.max(stroke.speed);
            if travel < stroke.best - TURNED || stroke.speed < stroke.top_speed * SLOWED {
                let top_speed = stroke.top_speed;
                self.stroke = None;
                self.high = lift;
                return Wheel::End(top_speed);
            }
            return Wheel::Travel(stroke.best);
        }
        let k = 1.0 - (-dt / MEMORY).exp() as f32;
        self.high = lift.max(self.high + (lift - self.high) * k);
        if self.high - lift <= START || speed <= 0.0 {
            return Wheel::Still;
        }
        self.stroke = Some(Stroke {
            from: self.high,
            best: START,
            speed,
            top_speed: speed,
        });
        Wheel::Start
    }
}
