//! Turns an index finger that moves like on a mouse wheel into strokes that can repeat forever.

/// What the virtual finger on the screen should do. Distances are in palm lengths of finger
/// movement, positive when the finger curls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wheel {
    Still,
    /// A stroke begins. True if the finger curls.
    Start(bool),
    /// Distance since the stroke began.
    Travel(f32),
    /// The stroke is over. Its speed per second lets the content roll on.
    End(f32),
}

/// Finger movement that starts a stroke. Trembling stays below half of this.
const START: f32 = 0.14;
/// Closing thumb and middle finger moves the index finger too. That is not a stroke.
const SETTLE: f64 = 0.12;
/// The finger has to come back before the next stroke. Only after resting this long at the end
/// does the way back count as a stroke itself, in the other direction.
const REST: f64 = 0.6;
/// Movement within this counts as resting.
const REST_RANGE: f32 = 0.1;
/// A finger resting lower than this is curled, wherever the last stroke ended.
const CURLED: f32 = 0.5;
/// A rest is remembered this long, until the movement after it is recognized.
const REST_VALID: f64 = 0.35;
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
    high: f32,
    low: f32,
    rest_at: f32,
    rest_since: f64,
    rested_until: f64,
    /// The last rest was in the curled position. Pausing half way must not turn the direction.
    rested_low: bool,
    /// Where the last curling stroke ended.
    bottom: f32,
    curls: bool,
    stroke: Option<Stroke>,
}

impl WheelDetector {
    pub fn new(lift: f32, time: f64) -> Self {
        Self {
            since: time,
            time,
            lift,
            high: lift,
            low: lift,
            rest_at: lift,
            rest_since: time,
            rested_until: f64::NEG_INFINITY,
            rested_low: false,
            bottom: 0.0,
            curls: true,
            stroke: None,
        }
    }

    pub fn update(&mut self, lift: f32, time: f64) -> Wheel {
        let dt = (time - self.time).max(1e-3);
        let speed = (self.lift - lift) / dt as f32;
        self.time = time;
        self.lift = lift;
        if (lift - self.rest_at).abs() > REST_RANGE {
            if time - self.rest_since >= REST {
                self.rested_until = time;
                self.rested_low = self.rest_at < CURLED.max(self.bottom + REST_RANGE);
            }
            self.rest_at = lift;
            self.rest_since = time;
        }
        if time - self.since < SETTLE {
            (self.high, self.low) = (lift, lift);
            return Wheel::Still;
        }
        let sign = if self.curls { 1.0 } else { -1.0 };
        if let Some(stroke) = &mut self.stroke {
            let travel = (stroke.from - lift) * sign;
            stroke.best = stroke.best.max(travel);
            let k = 1.0 - (-dt / SPEED_MEMORY).exp() as f32;
            stroke.speed += (speed * sign - stroke.speed) * k;
            stroke.top_speed = stroke.top_speed.max(stroke.speed);
            if travel < stroke.best - TURNED || stroke.speed < stroke.top_speed * SLOWED {
                let top_speed = stroke.top_speed;
                self.stroke = None;
                if self.curls {
                    self.bottom = lift;
                }
                (self.high, self.low) = (lift, lift);
                return Wheel::End(top_speed * sign);
            }
            return Wheel::Travel(stroke.best * sign);
        }
        let k = 1.0 - (-dt / MEMORY).exp() as f32;
        self.high = lift.max(self.high + (lift - self.high) * k);
        self.low = lift.min(self.low + (lift - self.low) * k);
        let rested = time - self.rested_until < REST_VALID;
        let curls = self.high - lift > START && speed > 0.0;
        let lifts = lift - self.low > START && speed < 0.0;
        if !(curls && (self.curls || rested) || lifts && (!self.curls || rested && self.rested_low))
        {
            return Wheel::Still;
        }
        self.curls = curls;
        self.rested_until = f64::NEG_INFINITY;
        self.stroke = Some(Stroke {
            from: if curls { self.high } else { self.low },
            best: START,
            speed: speed.abs(),
            top_speed: speed.abs(),
        });
        Wheel::Start(curls)
    }
}
