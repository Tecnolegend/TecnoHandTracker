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

/// Finger movement that starts a stroke, in units of [`crate::Hand::index_reach`]. The smallest curls of the owner
/// are 0.18.
const START: f32 = 0.13;
/// A curl is at least this fast, per second. Slower is a hand that relaxes.
const CURL_SPEED: f32 = 0.8;
/// The hand may move this much meanwhile, as a share of the finger movement. More means that the
/// hand moves and not the finger.
const STEADY: f32 = 0.6;
/// How quickly that movement is forgotten, in seconds. Before the curl it does not matter, or the
/// trembling of a raised hand would add up.
const SHAKEN_MEMORY: f64 = 0.25;
/// Closing thumb and middle finger moves the index finger too. That is not a stroke.
const SETTLE: f64 = 0.2;
/// How quickly older positions are forgotten, so slow drift never becomes a stroke.
const MEMORY: f64 = 0.6;
/// The finger was already this much lower in the picture before, or it may be one wrong picture.
const BEGUN: f32 = 0.03;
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
    /// How far the index finger is stretched.
    lift: f32,
    /// The value before, because one wrong picture is not a curl.
    before: (f32, f64),
    /// How far the hand moved lately, since the finger was highest.
    shaken: f32,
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
            before: (lift, time),
            shaken: 0.0,
            high: lift,
            stroke: None,
        }
    }

    /// `moved` is how far the whole hand went since the last picture, in palm lengths.
    pub fn update(&mut self, lift: f32, moved: f32, time: f64) -> Wheel {
        let dt = (time - self.time).max(1e-3);
        let before_lift = self.lift;
        let speed = (self.lift - lift) / dt as f32;
        let before = std::mem::replace(&mut self.before, (self.lift, self.time));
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
        // Seen twice, or a single spike upwards would look like a raised finger.
        let raised = lift.min(before_lift);
        self.high = raised.max(self.high + (lift - self.high) * k);
        self.shaken = if self.high <= raised {
            0.0
        } else {
            self.shaken * (-dt / SHAKEN_MEMORY).exp() as f32 + moved
        };
        let curled = self.high - lift;
        let speed = (before.0 - lift) / (time - before.1).max(1e-3) as f32;
        let sudden = self.high - self.before.0 < BEGUN;
        if curled <= START || sudden || speed < CURL_SPEED || self.shaken > curled * STEADY {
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
