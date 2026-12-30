//! Ties everything together: one camera frame in, cursor and event out.

use crate::aim::{Aim, Target};
use crate::gesture::{Event, Finger, Hold, HoldDetector, PinchDetector, grip_limit};
use crate::hand::landmark::{INDEX_MCP, INDEX_TIP, THUMB_TIP};
use crate::mapping::clamp_unit;
use crate::scroll::{Wheel, WheelDetector};
use crate::{Action, Hand, OneEuro, Pose, Settings, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Output {
    /// Screen position, 0 to 1.
    pub cursor: Vec2,
    /// False once the hand has been gone for a moment, or while paused.
    pub visible: bool,
    /// How far the pinch has closed, 0 to 1.
    pub pinch: f32,
    pub hold: Option<Hold>,
    pub hold_progress: f32,
    pub event: Event,
    /// Where `event` happens. Differs from the cursor while scrolling.
    pub touch: Vec2,
    /// With `Event::Up`: how fast the finger was, in screens per second, if it was a flick.
    pub fling: Vec2,
    pub paused: bool,
    /// The finger that touches the thumb.
    pub grip: Option<Finger>,
    /// The button or icon that a tap would hit, if auto aim found one.
    pub target: Option<Target>,
}

/// Pinching moves the fingertip, so a click goes where the cursor was when the fingers
/// began to close. They are searched for that moment this far back.
const LOOK_BACK: f64 = 0.35;
/// Fingers count as not yet closing above this share of their widest recent distance.
const STILL_OPEN: f32 = 0.9;
/// Fingers closed by this much, in palm lengths, are on their way to a pinch.
const CLOSING_BY: f32 = 0.12;
/// Only near a pinch, in multiples of the closing distance. The thumb may move freely before that.
const CLOSING_FROM: f32 = 1.9;
/// Released sooner than this is a tap. After it the finger goes down for real, and Android's own
/// long-press timer (about 0.4 s) starts. Pinching takes people longer than tapping glass.
const PRESS_AFTER: f64 = 0.4;
/// The hand still moves from closing the fingers this long. That is not a drag.
const SETTLE: f64 = 0.1;
/// Movement that turns a press into a drag, as a share of the shorter screen side.
const DRAG_SLOP: f32 = 0.08;
/// The hand itself has to move too, by this many palm lengths. Pinching alone moves thumb and index
/// finger by up to twice `DRAG_SLOP` when the hand is near the camera, but the hand by at most 0.12.
const DRAG_HAND: f32 = 0.18;
/// A hand that moves is about to drag, however slowly. In short screen sides behind the hand.
const STEADY: f32 = 0.012;
const STEADY_MEMORY: f64 = 0.15;
/// Android's long press comes this long after the finger went down. Dragging sooner scrolls.
const LONG_PRESS: f64 = 0.4;
/// Scrolling keeps to one axis if the movement across is less than this share of it.
const ON_AXIS: f32 = 0.45;
/// Turning off that axis by this much, in short screen sides, sets the drag free in every direction...
const TURNS_OFF: f32 = 0.06;
/// ...if it is this share of the movement along the axis in the same time...
const TURNED_OFF: f32 = 0.6;
/// ...which is about this long, in seconds.
const TURN_MEMORY: f64 = 0.2;
/// Width of a camera picture that is held upright, divided by its height.
const UPRIGHT: f32 = 0.75;
/// Sideways, pages have to follow a small movement of the hand.
const SIDE_GAIN: f32 = 2.0;
/// A sideways scroll starts at least this far from the edge it moves to, and stops before the
/// edge, because the finger still has to be moving when it leaves the screen.
const SIDE_ROOM: f32 = 0.45;
const SIDE_EDGE: f32 = 0.12;
/// People slow down before they let go. If a sideways scroll was still moving this recently, it
/// leaves at least this fast, in screens per second, so launchers turn the page.
const SIDE_RECENT: f64 = 0.35;
const SIDE_FLING: f32 = 2.0;
const SIDE_MOVING: f32 = 0.4;
/// Slower than this at the end, in short screen sides per second, content just stops.
const FLING_FROM: f32 = 0.5;
const FLING_MAX: f32 = 6.0;
/// Screen distance, in short sides, per palm length the scrolling finger moves.
const WHEEL_GAIN: f32 = 0.9;
/// Each stroke rolls on at least this fast, so it always turns a page and never clicks.
const WHEEL_FLING_FROM: f32 = 1.5;
/// The virtual finger starts at least this far from the edge it moves to.
const WHEEL_ROOM: f32 = 0.45;
/// A hand that just appeared is still on its way, so its shapes mean nothing yet.
const ARRIVING: f64 = 0.3;
/// The index finger has to point, or be raised to scroll, in this many findings in a row before the cursor shows. What is
/// taken for a hand by mistake, or rests on a chin, rarely does.
const WAKES: u32 = 3;
/// A hand that neither points nor holds something for this long lets go of the cursor. The next time
/// it points, the cursor starts at the finger.
const RELAXED: f64 = 0.7;
/// No two pictures come quicker after each other, in seconds.
const SHORTEST: f64 = 0.004;
/// How quickly the measured speed of a drag follows the hand.
const SPEED_MEMORY: f64 = 0.05;
/// The hand may disappear this long before the cursor hides and touches end.
const LOST_AFTER: f64 = 0.35;
/// It stays visible for longer, so it does not blink when the detector misses the hand for a moment.
const HIDE_AFTER: f64 = 1.0;
/// A hand that comes back in that time and this near goes on without a jump.
const BACK_AGAIN: f32 = 0.25;
/// After being locked the cursor goes on from where it stands. Its distance to the finger shrinks
/// only while the hand moves, over about this share of the screen, so it never moves by itself.
const CATCH_UP: f32 = 0.35;
/// After a moment in which the finger was hidden or blurred, the cursor glides back to it this quickly,
/// in seconds. There it was no gesture that moved the fingertip, so nothing is worth keeping.
const GLIDES_BACK: f32 = 0.08;
/// A hand that holds the grip for scrolling and goes this far, in palm lengths, without a stroke is
/// pointing, with its thumb near the middle finger. Real scrolling was filmed with up to 0.42, pointing
/// that was taken for it with 1.8 and more.
const WANDERS: f32 = 0.8;
/// A hand that is this many palm lengths away from where it should be was probably misdetected.
/// It only counts if the next picture agrees.
const LEAP: f32 = 0.9;
/// Older positions say little about where the hand should be.
const LEAP_MEMORY: f64 = 0.15;
/// Hold progress from which the cursor stands still. Pointing with an open hand looks like the
/// start of a hold, so an early stop would make the cursor stick again and again.
const FREEZE_AT: f32 = 0.6;
/// A gesture that goes on while it is held waits this long, in seconds, and then repeats this often.
const REPEATS_AFTER: f64 = 0.6;
const REPEATS_EVERY: f64 = 0.2;

/// Enough for `LOOK_BACK` at 60 frames per second.
const HISTORY: usize = 32;

#[derive(Clone, Copy, Debug)]
struct Past {
    time: f64,
    cursor: Vec2,
    pinch: f32,
}

#[derive(Clone, Copy, Debug)]
struct Touch {
    since: f64,
    lock: Vec2,
    /// Mapped finger position when the pinch began, or when the drag did.
    grab: Vec2,
    /// The very first position.
    start: Vec2,
    /// The middle of the hand when the pinch began.
    hand: Vec2,
    /// Where the virtual finger is.
    finger: Vec2,
    speed: Vec2,
    /// When the finger went down.
    down: Option<f64>,
    dragging: bool,
    /// Dragging without a long press first.
    scrolling: bool,
    /// Follows the hand slowly, to tell a moving hand from a steady one.
    rest: Vec2,
    /// Follows the hand too, to notice that a drag turns another way.
    turn: Vec2,
    /// How much of the movement in each direction counts.
    gain: Vec2,
    /// Sideways scrolling: when it last moved for real, and which way.
    moved: Option<(f64, f32)>,
}

impl Touch {
    fn is_sideways(&self) -> bool {
        self.scrolling && self.gain.y == 0.0
    }
}

/// Where the hand was, to notice leaps.
#[derive(Clone, Copy, Debug)]
struct Seen {
    time: f64,
    center: Vec2,
    speed: Vec2,
}

#[derive(Clone, Copy, Debug)]
struct Scroll {
    wheel: WheelDetector,
    /// Where the current stroke began.
    start: Vec2,
    finger: Vec2,
    /// Where the hand was in the last picture.
    center: Vec2,
    /// Where it was when the grip began, or after the last stroke.
    rest: Vec2,
    down: bool,
}

/// A finger this far from the cursor, in short sides of the screen at full smoothing, is moved on
/// purpose.
const STILL: f32 = 0.012;
/// How soon the cursor has caught up with a finger that far away, in seconds.
const FOLLOWS: f32 = 0.03;
/// A hand held still in the air sways by 20 to 45 pixels of a 720 pixel wide screen within a second. Slower than
/// `SWAYS`, in short sides per second at medium smoothing, the cursor hardly goes along; from `MOVES` on it goes
/// all the way. In between it is something of both.
const SWAYS: f32 = 0.08;
const MOVES: f32 = 0.25;
/// This much of the swaying still shows, so the cursor never feels stuck.
const SWAY_SHOWS: f32 = 0.05;
/// The cursor falls back at most this far, in short sides at medium smoothing...
const SLACK: f32 = 0.05;
/// ...and catches up while the hand moves, over about this way. Never by itself.
const SLACK_BACK: f32 = 0.04;
/// How quickly the speed that decides follows the hand, in seconds. Swaying back and forth cancels out.
const DRIFT_MEMORY: f32 = 0.1;
/// Somebody whose hand sways more gets up to this much more calm...
const MOST_CALM: f32 = 2.0;
/// ...measured by the usual speed of a hand that rests, in short sides per second. The hand of the film has this one.
const USUAL_SWAY: f32 = 0.045;
/// Faster than this a hand does not rest, so nothing is learned from it.
const RESTS: f32 = 0.2;
/// Nor right after a movement, in seconds: that is when people correct where they point.
const RESTS_AFTER: f32 = 1.2;
/// How quickly that is learned, in seconds.
const SWAY_MEMORY: f32 = 1.5;
/// A finger that rested cannot be this far away in the next picture, in short sides. The points are wrong, unless the
/// picture after that agrees.
const JUMP: f32 = 0.05;
/// How quickly the cursor gets to the edge of the screen when the hand points beyond, in seconds.
const TO_EDGE: f32 = 0.1;
/// Pictures whose cursor position is remembered, for the time detection takes.
const TRAIL: usize = 16;

pub struct Engine {
    settings: Settings,
    /// Screen width divided by the shorter side, and height likewise.
    screen: Vec2,
    pointer: OneEuro,
    grip: OneEuro,
    pinch: PinchDetector,
    holds: HoldDetector,
    history: [Past; HISTORY],
    history_next: usize,
    touch: Option<Touch>,
    scroll: Option<Scroll>,
    cursor: Vec2,
    /// Where the cursor would be without auto aim.
    free: Vec2,
    /// `free` without the trembling of a hand that is held still.
    calm: Vec2,
    /// Speed of the finger, in short sides per second.
    drift: Vec2,
    /// How far the cursor fell back behind a hand that sways, in short sides.
    slack: Vec2,
    /// How fast this hand sways while it rests, in short sides per second.
    swaying: f32,
    /// How long it has rested, in seconds.
    resting: f32,
    /// Where the finger was last, when, and whether it was doubted since.
    believed: (Vec2, f64, bool),
    aim: Aim,
    /// Distance between the shown cursor and the finger after a lock.
    offset: Vec2,
    /// Mapped finger position in the last picture.
    pointed: Option<Vec2>,
    /// When that picture was taken. Later than `last_frame` if `follow` is used.
    pointed_at: f64,
    /// From the index fingertip to the point that drags.
    grip_from_tip: Vec2,
    trail: [(f64, Vec2); TRAIL],
    trail_next: usize,
    last: Output,
    frozen: bool,
    /// The cursor stands still only because the finger was not seen pointing.
    lapsed: bool,
    /// The cursor is on its way back to the finger after that.
    gliding: bool,
    seen: Option<Seen>,
    doubted: bool,
    last_seen: Option<f64>,
    /// When the hand was seen last before it was lost.
    gone_since: f64,
    appeared: f64,
    /// The hand has pointed, so it moves the cursor. Before that it can only hold a shape.
    awake: bool,
    /// It has just woken up: the cursor starts at the finger, not where it last stood.
    fresh: bool,
    /// Findings in a row in which it pointed while it was not awake.
    pointing: u32,
    /// When an awake hand last pointed or held something.
    busy_at: f64,
    last_frame: f64,
    paused: bool,
    holds_on: bool,
    /// When a gesture that goes on while it is held did something last.
    repeated_at: f64,
}

impl Engine {
    pub fn new(settings: Settings, width: f32, height: f32) -> Self {
        let (cutoff, beta) = settings.filter();
        let mut engine = Self {
            settings,
            screen: Vec2::new(1.0, 1.0),
            pointer: OneEuro::new(cutoff, beta),
            grip: OneEuro::new(cutoff, beta),
            pinch: PinchDetector::default(),
            holds: HoldDetector::default(),
            history: [Past {
                time: f64::NEG_INFINITY,
                cursor: Vec2::default(),
                pinch: 0.0,
            }; HISTORY],
            history_next: 0,
            touch: None,
            scroll: None,
            cursor: Vec2::new(0.5, 0.5),
            free: Vec2::new(0.5, 0.5),
            calm: Vec2::new(0.5, 0.5),
            drift: Vec2::default(),
            slack: Vec2::default(),
            swaying: USUAL_SWAY,
            resting: 0.0,
            believed: (Vec2::default(), f64::NEG_INFINITY, false),
            aim: Aim::default(),
            offset: Vec2::default(),
            pointed: None,
            pointed_at: f64::NEG_INFINITY,
            grip_from_tip: Vec2::default(),
            trail: [(f64::NEG_INFINITY, Vec2::default()); TRAIL],
            trail_next: 0,
            last: Output::default(),
            frozen: false,
            lapsed: false,
            gliding: false,
            seen: None,
            doubted: false,
            last_seen: None,
            gone_since: f64::NEG_INFINITY,
            appeared: f64::NEG_INFINITY,
            awake: false,
            fresh: false,
            pointing: 0,
            busy_at: f64::NEG_INFINITY,
            last_frame: f64::NEG_INFINITY,
            paused: false,
            holds_on: true,
            repeated_at: f64::NEG_INFINITY,
        };
        engine.set_screen(width, height);
        engine
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let (cutoff, beta) = settings.filter();
        self.pointer.configure(cutoff, beta);
        self.grip.configure(cutoff, beta);
        if !settings.auto_aim {
            self.set_targets(std::iter::empty());
        }
        self.settings = settings;
    }

    pub fn set_screen(&mut self, width: f32, height: f32) {
        let short = width.min(height);
        if short > 0.0 {
            self.screen = Vec2::new(width / short, height / short);
        }
    }

    /// What auto aim may aim at. Ignored while it is switched off.
    pub fn set_targets(&mut self, targets: impl Iterator<Item = Target>) {
        let on = self.settings.auto_aim;
        self.aim.set_targets(targets.filter(|_| on), self.screen);
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// While calibrating, an open hand held still in a corner is no gesture.
    pub fn set_holds(&mut self, on: bool) {
        self.holds_on = on;
        self.holds.reset();
    }

    /// Returns the event that ends a touch in progress, if any.
    pub fn set_paused(&mut self, paused: bool) -> Event {
        let event = self.end_touch(false);
        self.paused = paused;
        self.holds.reset();
        event
    }

    /// `time` in seconds, from the camera's clock. `hand` is `None` when nothing was found.
    pub fn process(&mut self, hand: Option<&Hand>, time: f64) -> Output {
        self.process_late(hand, time, None)
    }

    /// Like `process`, for a detector that takes longer than a picture lasts. `tip` is where the
    /// fingertip is by now, upright and mirrored, and when that was.
    pub fn process_late(
        &mut self,
        hand: Option<&Hand>,
        time: f64,
        tip: Option<(Vec2, f64)>,
    ) -> Output {
        if time <= self.last_frame {
            return self.output(Event::None);
        }
        let dt = (time - self.last_frame).min(1.0);
        self.last_frame = time;
        let out = match hand.filter(|h| h.is_valid()) {
            Some(hand) if self.is_leap(hand, time) => self.output(Event::None),
            Some(hand) => self.track(hand, time, dt, tip),
            None => self.lost(time),
        };
        self.last = out;
        out
    }

    /// Moves the cursor or the finger of a drag along with the fingertip, before the detector has
    /// seen the picture taken at `time`. Everything else waits for `process`. Returns nothing if
    /// nothing moves.
    pub fn follow(&mut self, tip: Vec2, time: f64) -> Option<Output> {
        let dt = time - self.pointed_at;
        if dt <= 0.0 || self.paused || self.last_seen.is_none() || !self.awake {
            return None;
        }
        let area = self.settings.active_area();
        let sensitivity = self.settings.sensitivity;
        let map = |p| area.map(p, sensitivity);
        let (pointer, grip) = (map(tip), map(tip + self.grip_from_tip));
        self.pointed_at = time;
        let pointer = self.believe(pointer, time);
        let pointer = self.pointer.filter(pointer, time);
        let step = pointer - self.pointed.replace(pointer).unwrap_or(pointer);
        let mut event = Event::None;
        if let Some(mut touch) = self.touch {
            if !touch.dragging || touch.down.is_none() || self.pinch.is_opening() {
                return None;
            }
            let grip = self.grip.filter(grip, time);
            event = carry(&mut touch, grip, time, dt.min(1.0));
            self.touch = Some(touch);
        } else if self.frozen || self.scroll.is_some() {
            return None;
        } else {
            self.point(pointer, step, time, dt.min(1.0));
        }
        Some(Output {
            hold: self.last.hold,
            hold_progress: self.last.hold_progress,
            pinch: self.last.pinch,
            target: self.last.target.and(self.aim.current()),
            ..self.output(event)
        })
    }

    pub fn sees_hand(&self) -> bool {
        self.last_seen.is_some()
    }

    /// Moves the cursor. `step` is how far the finger moved, on the screen.
    fn point(&mut self, pointer: Vec2, step: Vec2, time: f64, dt: f64) {
        let target = clamp_unit(pointer);
        if std::mem::take(&mut self.frozen) {
            self.offset = self.cursor - target;
            self.calm = self.cursor;
            self.slack = Vec2::default();
            self.drift = Vec2::default();
            self.aim.settle();
            self.gliding = std::mem::take(&mut self.lapsed);
        } else {
            // Pushing on at an edge of the screen or of the hand area uses the distance up.
            let pushed = clamp_unit(self.free + step) - target;
            let mut keep = (-step.length() / CATCH_UP).exp();
            if self.gliding {
                keep *= (-dt as f32 / GLIDES_BACK).exp();
                self.gliding = self.short_sides(self.offset).length() > STILL;
            }
            self.offset = Vec2::new(
                shrink(self.offset.x, pushed.x) * keep,
                shrink(self.offset.y, pushed.y) * keep,
            );
        }
        let free = target + self.offset;
        let slack = self.fall_back(free, step, dt as f32);
        self.free = clamp_unit(free - slack);
        // The quicker of both: a hand that sets off is on its way at once, one that turns back is not at rest.
        let now = self.short_sides(step).length() / dt as f32;
        let speed = self.drift.length().max(now);
        // No hand in the air is ever quite still. The nearer the finger is to where the cursor
        // rests, the slower the cursor comes after it, so trembling hardly shows. It is never held
        // back altogether: letting go would be a jump.
        let away = self.free - self.calm;
        let far = self.short_sides(away).length();
        let still = STILL * self.settings.smoothing;
        let pull = if still > 0.0 { far / still } else { 1e3 };
        let share = 1.0 - (-(pull * pull) * dt as f32 / FOLLOWS).exp();
        self.calm = self.calm + away * share;
        // The very edge has to be reachable.
        let edge = |free: f32, calm: f32| {
            if free <= 0.0 || free >= 1.0 {
                free
            } else {
                calm
            }
        };
        self.calm = Vec2::new(
            edge(self.free.x, self.calm.x),
            edge(self.free.y, self.calm.y),
        );
        // Trembling looks fast from one picture to the next, but it leads nowhere.
        let rests = self.drift.length() < RESTS;
        self.cursor = clamp_unit(self.aim.update(self.calm, speed, rests, dt, self.screen));
        self.trail[self.trail_next] = (time, self.cursor);
        self.trail_next = (self.trail_next + 1) % TRAIL;
    }

    /// One wrong position of a finger that rests is passed over.
    fn believe(&mut self, pointer: Vec2, time: f64) -> Vec2 {
        let (last, then, doubted) = self.believed;
        if time <= then {
            return last;
        }
        let jumps = self.short_sides(pointer - last).length() > JUMP;
        let rested = time - then < LEAP_MEMORY && self.drift.length() < MOVES;
        if jumps && rested && !doubted {
            self.believed = (last, time, true);
            return last;
        }
        self.believed = (pointer, time, false);
        pointer
    }

    /// How far the cursor stays behind `free`, because a hand in the air is never still.
    fn fall_back(&mut self, free: Vec2, step: Vec2, dt: f32) -> Vec2 {
        // The root, so that small movements get through at the steadiest setting, too.
        let speed = self.drift.length();
        self.resting = if speed < RESTS {
            self.resting + dt
        } else {
            0.0
        };
        if self.resting > RESTS_AFTER {
            let learns = 1.0 - (-dt / SWAY_MEMORY).exp();
            self.swaying += (speed - self.swaying) * learns;
        }
        let calm = (self.swaying / USUAL_SWAY).clamp(1.0, MOST_CALM);
        let smoothing = (self.settings.smoothing * 2.0).sqrt() * calm;
        let step = self.short_sides(step);
        let follow = 1.0 - (-dt / DRIFT_MEMORY).exp();
        self.drift = self.drift.lerp(step * (1.0 / dt), follow);
        let (sways, moves) = (SWAYS * smoothing, (MOVES * smoothing).max(1e-3));
        let k = ((self.drift.length() - sways) / (moves - sways)).clamp(0.0, 1.0);
        let goes = SWAY_SHOWS + (1.0 - SWAY_SHOWS) * k * k * (3.0 - 2.0 * k);
        let back = (-goes * step.length() / SLACK_BACK).exp();
        self.slack = (self.slack + step * (1.0 - goes)) * back;
        let most = SLACK * smoothing;
        let long = self.slack.length();
        if long > most {
            self.slack = self.slack * (most / long);
        }
        let inside = |v: f32| v > 0.0 && v < 1.0;
        let edge = (-dt / TO_EDGE).exp();
        self.slack.x *= if inside(free.x) { 1.0 } else { edge };
        self.slack.y *= if inside(free.y) { 1.0 } else { edge };
        Vec2::new(self.slack.x / self.screen.x, self.slack.y / self.screen.y)
    }

    /// Where the cursor was when a picture was taken.
    fn cursor_at(&self, time: f64) -> Vec2 {
        self.trail
            .iter()
            .filter(|(at, _)| *at <= time)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(self.cursor, |(_, cursor)| *cursor)
    }

    /// The detector sometimes sees the hand somewhere else for one picture.
    fn is_leap(&mut self, hand: &Hand, time: f64) -> bool {
        let center = hand.center();
        let last = self.seen.filter(|s| time - s.time < LEAP_MEMORY);
        if let Some(s) = last {
            let expected = s.center + s.speed * (time - s.time) as f32;
            let away = hand.moved_from(expected).min(hand.moved_from(s.center));
            if away > LEAP && !self.doubted {
                self.doubted = true;
                return true;
            }
        }
        // After a leap that turned out to be real, the speed would be nonsense.
        let speed = last.filter(|_| !self.doubted).map_or(Vec2::default(), |s| {
            (center - s.center) * (1.0 / (time - s.time) as f32)
        });
        self.doubted = false;
        self.seen = Some(Seen {
            time,
            center,
            speed,
        });
        false
    }

    fn output(&self, event: Event) -> Output {
        Output {
            cursor: self.cursor,
            visible: (self.awake || self.is_lingering()) && !self.paused,
            event,
            touch: self.touch.map_or(self.cursor, |t| t.finger),
            paused: self.paused,
            grip: self.pinch.held(),
            ..Default::default()
        }
    }

    fn is_lingering(&self) -> bool {
        self.last_frame - self.gone_since <= HIDE_AFTER
    }

    fn lost(&mut self, time: f64) -> Output {
        if self.last_seen.is_some_and(|seen| time - seen <= LOST_AFTER) {
            return self.output(Event::None);
        }
        let touch = self.touch.map(|t| t.finger);
        let event = if let Some(seen) = self.last_seen.take() {
            if std::mem::take(&mut self.awake) {
                self.gone_since = seen;
            }
            self.pointing = 0;
            self.pointer.reset();
            self.holds.reset();
            self.pinch = PinchDetector::default();
            self.offset = Vec2::default();
            self.pointed = None;
            self.aim.release();
            self.frozen = false;
            // A drag ends where it is. A press must not click by accident.
            self.end_touch(true)
        } else {
            Event::None
        };
        Output {
            touch: touch.unwrap_or(self.cursor),
            ..self.output(event)
        }
    }

    fn end_touch(&mut self, finish_drag: bool) -> Event {
        if self.scroll.take().is_some_and(|s| s.down) {
            return Event::Cancel;
        }
        match self.touch.take() {
            Some(t) if t.down.is_some() && t.dragging && finish_drag => Event::Up,
            Some(t) if t.down.is_some() => Event::Cancel,
            _ => Event::None,
        }
    }

    fn track(&mut self, hand: &Hand, time: f64, dt: f64, ahead: Option<(Vec2, f64)>) -> Output {
        let seen = hand.point(INDEX_TIP);
        let (tip, now) = ahead.filter(|a| a.1 >= time).unwrap_or((seen, time));
        let now = now.max(self.pointed_at);
        let now_dt = (now - self.pointed_at).min(1.0);
        self.pointed_at = now;
        let back = self.last_seen.replace(time).is_none();
        if back {
            self.appeared = time;
        }
        let arriving = time - self.appeared < ARRIVING;
        let area = self.settings.active_area();
        let sensitivity = self.settings.sensitivity;
        let map = |p| area.map(p, sensitivity);
        let pointer = self.believe(map(tip), now);
        let pointer = self.pointer.filter(pointer, now);
        if back
            && self.is_lingering()
            && hand.is_pointing(true)
            && clamp_unit(pointer).distance(self.cursor) < BACK_AGAIN
        {
            self.frozen = true; // Goes on from where the cursor still stands.
            self.lapsed = false;
            self.awake = true;
            self.fresh = false;
            self.busy_at = time;
        }
        let points = hand.is_pointing(self.awake);
        let ready = points || hand.is_ready_to_scroll(grip_limit(self.settings.pinch));
        self.pointing = if ready { self.pointing + 1 } else { 0 };
        let wakes = !self.awake && self.pointing >= WAKES;
        if wakes {
            self.awake = true;
            self.busy_at = time;
            self.fresh = true;
        }
        // Half fingertips, half knuckle, so opening or closing the fingers hardly moves it.
        let fingertips = hand.point(INDEX_TIP).lerp(hand.point(THUMB_TIP), 0.5);
        self.grip_from_tip = fingertips.lerp(hand.point(INDEX_MCP), 0.5) - seen;
        let grip_raw = map(tip + self.grip_from_tip);

        // In a fist the thumb touches other fingers, which must not interrupt it as a pinch.
        let held = self.holds.held();
        let shows = |h: Hold| hand.still_shows(h.pose());
        let is_fist = !self.pinch.is_held()
            && (hand.pose() == Some(Pose::Fist) || (held == Some(Hold::Fist) && shows(Hold::Fist)));
        let finger = if is_fist || !self.awake {
            self.pinch = PinchDetector::default();
            None
        } else {
            self.pinch.update(hand, self.settings.pinch, dt)
        };
        let scrolls = matches!(finger, Some(Finger::Middle | Finger::Ring));
        let wanders = scrolls
            && self
                .scroll
                .is_some_and(|s| !s.down && hand.moved_from(s.rest) > WANDERS);
        let finger = if wanders {
            self.pinch.let_go(hand);
            self.scroll = None;
            None
        } else {
            finger
        };
        let wanted = match finger {
            Some(_) => None,
            None if arriving || !self.holds_on => None,
            None => hand
                .pose()
                .map(Hold::from)
                .filter(|h| {
                    hand.points_up()
                        || !matches!(h, Hold::Palm | Hold::Victory | Hold::Rock | Hold::Three)
                })
                .or(held.filter(|h| shows(*h)))
                .filter(|h| self.is_active(*h)),
        };
        let exact = wanted.is_some() && wanted == hand.pose().map(Hold::from);
        let holding = self.holds.update(hand, wanted, exact, time);
        // Once it has fired, the hand is free to move the cursor again, unless it goes on.
        let holding = holding.filter(|h| !h.done || self.settings.mapping.action(h.hold).repeats());

        if points || finger.is_some() || self.touch.is_some() {
            self.busy_at = time;
        } else if self.awake && time - self.busy_at > RELAXED {
            self.awake = false;
        }

        let mut event = Event::None;
        if let Some(h) = holding.filter(|h| h.fired) {
            event = self.trigger(h.hold);
            self.repeated_at = time + REPEATS_AFTER - REPEATS_EVERY;
        } else if let Some(h) = holding.filter(|h| h.done)
            && exact
            && time - self.repeated_at >= REPEATS_EVERY
        {
            event = self.trigger(h.hold);
            self.repeated_at = time;
        }

        let before = self.touch;
        let mut fling = Vec2::default();
        if self.paused {
            self.touch = None;
        } else if finger == Some(Finger::Index) {
            event = self.press(hand, grip_raw, (time, dt), (now, now_dt));
        } else if self.touch.is_some() {
            event = self.release(hand);
            if event == Event::Up {
                fling = before.map_or(fling, |t| self.fling(&t, time));
            }
        }

        let mut scrolled = None;
        if self.paused {
            self.scroll = None;
        } else if let Some(grip @ (Finger::Middle | Finger::Ring)) = finger {
            (event, scrolled, fling) = self.wheel(hand, grip == Finger::Ring, time);
        } else if let Some(s) = self.scroll.take().filter(|s| s.down) {
            (event, scrolled) = (Event::Cancel, Some(s.finger));
        }

        // `event` covers the frame that ends a touch: it has to end where it was.
        let busy = self.touch.is_some()
            || event != Event::None
            || finger.is_some()
            || !self.awake
            || holding.is_some_and(|h| h.progress >= FREEZE_AT);
        // A hidden finger looks bent, as if it was about to pinch. If it was, it is busy soon.
        let frozen = busy || !points || self.is_closing(hand, time);
        self.lapsed = wanders || (!busy && (self.lapsed || !self.frozen));
        let step = pointer - self.pointed.replace(pointer).unwrap_or(pointer);
        if frozen {
            self.frozen = true;
        } else {
            // `follow` leaves a cursor that stands still alone, but has already used up the time.
            let fresh = std::mem::take(&mut self.fresh);
            if fresh {
                self.frozen = false;
                self.offset = Vec2::default();
            }
            if now_dt > 0.0 || self.frozen || fresh {
                self.point(pointer, step, now, now_dt.max(SHORTEST));
            }
            self.history[self.history_next] = Past {
                time,
                cursor: self.cursor_at(time),
                pinch: hand.index_pinch(),
            };
            self.history_next = (self.history_next + 1) % HISTORY;
        }

        // The content moves away from under the target.
        let moving = scrolled.is_some() || self.touch.is_some_and(|t| t.dragging);
        if moving {
            self.aim.release();
        }
        let open = self.settings.pinch * 2.5;
        let closing = (open - hand.index_pinch()) / (open - self.settings.pinch);
        Output {
            // The ring that shows how long to hold needs a cursor around it.
            visible: (self.awake || self.is_lingering() || holding.is_some()) && !self.paused,
            pinch: if finger.is_some() {
                1.0
            } else {
                closing.clamp(0.0, 1.0)
            },
            hold: holding.map(|h| h.hold),
            hold_progress: holding.map_or(0.0, |h| h.progress),
            touch: scrolled
                .or(self.touch.or(before).map(|t| t.finger))
                .unwrap_or(self.cursor),
            fling,
            target: self.aim.current().filter(|_| !moving),
            ..self.output(event)
        }
    }

    /// The index finger is a mouse wheel. Which finger the thumb holds decides the direction:
    /// the middle finger for down, the ring finger for up.
    fn wheel(&mut self, hand: &Hand, up: bool, time: f64) -> (Event, Option<Vec2>, Vec2) {
        let lift = hand.index_reach();
        let mut s = self.scroll.unwrap_or(Scroll {
            wheel: WheelDetector::new(lift, time),
            start: self.cursor,
            finger: self.cursor,
            center: hand.center(),
            rest: hand.center(),
            down: false,
        });
        let moved = hand.moved_from(s.center);
        s.center = hand.center();
        // Further down in the content means that the finger on the glass moves up.
        let direction = if up { 1.0 } else { -1.0 };
        let on_screen = |v: f32| Vec2::new(0.0, v * direction * WHEEL_GAIN / self.screen.y);
        let mut fling = Vec2::default();
        let event = match s.wheel.update(lift, moved, time) {
            Wheel::Still => Event::None,
            Wheel::Start => {
                let y = if up {
                    self.cursor.y.clamp(0.1, 1.0 - WHEEL_ROOM)
                } else {
                    self.cursor.y.clamp(WHEEL_ROOM, 0.9)
                };
                // The very edges belong to system gestures.
                s.start = Vec2::new(self.cursor.x.clamp(0.1, 0.9), y);
                s.finger = s.start;
                s.down = true;
                Event::Down
            }
            Wheel::Travel(distance) => {
                s.finger = clamp_unit(s.start + on_screen(distance));
                Event::Move
            }
            Wheel::End(speed) => {
                let from = WHEEL_FLING_FROM / WHEEL_GAIN;
                fling = on_screen(speed.clamp(from, FLING_MAX / WHEEL_GAIN));
                s.down = false;
                s.rest = s.center;
                Event::Up
            }
        };
        self.scroll = Some(s);
        (event, Some(s.finger), fling)
    }

    /// While paused, only the gesture that resumes is listened to.
    fn is_active(&self, hold: Hold) -> bool {
        match self.settings.mapping.action(hold) {
            Action::None => false,
            Action::PauseResume => true,
            _ => !self.paused,
        }
    }

    fn trigger(&mut self, hold: Hold) -> Event {
        let action = self.settings.mapping.action(hold);
        if action == Action::PauseResume {
            self.paused = !self.paused;
        }
        Event::Trigger(action)
    }

    /// `now` and `now_dt` belong to the finger, which may be ahead of the shape of the hand.
    fn press(
        &mut self,
        hand: &Hand,
        grip_raw: Vec2,
        (time, dt): (f64, f64),
        (now, now_dt): (f64, f64),
    ) -> Event {
        let Some(mut touch) = self.touch else {
            self.grip.reset();
            let grab = self.grip.filter(grip_raw, now);
            let before = self.cursor_before_pinch(time);
            // The pull may not have arrived yet.
            let lock = self
                .aim
                .current()
                .map_or(before, |t| t.point(before, self.screen));
            self.cursor = lock;
            self.touch = Some(Touch {
                since: time,
                lock,
                grab,
                start: grab,
                hand: hand.center(),
                finger: lock,
                speed: Vec2::default(),
                down: None,
                dragging: false,
                scrolling: false,
                rest: grab,
                turn: grab,
                gain: Vec2::new(1.0, 1.0),
                moved: None,
            });
            return Event::None;
        };
        let grip = self.grip.filter(grip_raw, now);
        let far = |v: Vec2| self.short_sides(v).length() > DRAG_SLOP;
        // A quick flick is already far away by the time the fingers would have settled.
        if !touch.dragging && time - touch.since < SETTLE && !far(grip - touch.start) {
            touch.grab = grip;
        }
        let follow = 1.0 - (-dt / STEADY_MEMORY).exp() as f32;
        touch.rest = touch.rest.lerp(grip, follow);
        let steady = self.short_sides(grip - touch.rest).length() < STEADY;
        let starts_drag = !touch.dragging
            && hand.moved_from(touch.hand) > DRAG_HAND
            && (far(grip - touch.grab) || far(grip - touch.start));
        if starts_drag {
            touch.dragging = true;
            touch.scrolling = touch.down.is_none_or(|at| time - at < LONG_PRESS);
            if touch.scrolling {
                self.start_scroll(&mut touch, grip);
            }
            // Starts from here, or the content would jump.
            touch.grab = grip;
            touch.turn = grip;
        }
        if touch.dragging && (touch.gain.x == 0.0 || touch.gain.y == 0.0) {
            let turned = self.short_sides(grip - touch.turn);
            let way = self.hand_way(grip - touch.turn);
            let (far, along, across) = if touch.gain.x == 0.0 {
                (turned.x.abs(), way.y.abs(), way.x.abs())
            } else {
                (turned.y.abs(), way.x.abs(), way.y.abs())
            };
            if far > TURNS_OFF && across > along * TURNED_OFF {
                touch.gain = Vec2::new(1.0, 1.0);
                touch.lock = touch.finger;
                touch.grab = grip;
            }
            let k = 1.0 - (-dt / TURN_MEMORY).exp() as f32;
            touch.turn = touch.turn.lerp(grip, k);
        }
        let event = if touch.down.is_none() {
            if touch.dragging || (steady && time - touch.since >= PRESS_AFTER) {
                // Lands first; movement follows on the next frame.
                touch.down = Some(time);
                Event::Down
            } else {
                Event::None
            }
        } else if touch.dragging && !starts_drag && !self.pinch.is_opening() {
            carry(&mut touch, grip, now, now_dt)
        } else {
            Event::None
        };
        self.touch = Some(touch);
        event
    }

    /// Decides the direction, so a slightly slanted swipe does not also move what is below.
    fn start_scroll(&self, touch: &mut Touch, grip: Vec2) {
        let way = self.hand_way(grip - touch.start);
        if way.y.abs() < way.x.abs() * ON_AXIS {
            touch.gain = Vec2::new(SIDE_GAIN, 0.0);
            // A finger that is already down cannot start anywhere else.
            if touch.down.is_none() {
                touch.lock.x = if way.x > 0.0 {
                    touch.lock.x.clamp(SIDE_EDGE, 1.0 - SIDE_ROOM)
                } else {
                    touch.lock.x.clamp(SIDE_ROOM, 1.0 - SIDE_EDGE)
                };
                touch.finger = touch.lock;
            }
        } else if way.x.abs() < way.y.abs() * ON_AXIS {
            touch.gain = Vec2::new(0.0, 1.0);
        }
    }

    /// The direction in which the hand moved, for a movement on the screen. A tall screen makes a slightly
    /// slanted movement of the hand a steep one.
    fn hand_way(&self, v: Vec2) -> Vec2 {
        let area = self.settings.active_area();
        Vec2::new(
            v.x * (area.right - area.left) * UPRIGHT,
            v.y * (area.bottom - area.top),
        )
    }

    /// In units of the shorter screen side, so distances mean the same in every direction.
    fn short_sides(&self, v: Vec2) -> Vec2 {
        Vec2::new(v.x * self.screen.x, v.y * self.screen.y)
    }

    /// Letting go while moving keeps the content moving, and turns the page in apps that show
    /// one video or picture at a time.
    fn fling(&self, touch: &Touch, time: f64) -> Vec2 {
        if touch.is_sideways()
            && let Some((_, way)) = touch.moved.filter(|(at, _)| time - at < SIDE_RECENT)
        {
            let speed = (touch.speed.x * way).clamp(SIDE_FLING, FLING_MAX);
            return Vec2::new(speed * way, 0.0);
        }
        let speed = self.short_sides(touch.speed).length();
        if !touch.scrolling || speed < FLING_FROM {
            return Vec2::default();
        }
        touch.speed * (FLING_MAX / speed).min(1.0)
    }

    fn release(&mut self, hand: &Hand) -> Event {
        let Some(touch) = self.touch.take() else {
            return Event::None;
        };
        // Closing the hand to a fist passes through a pinch. That is not a click.
        let fist = hand.pose() == Some(Pose::Fist);
        match (touch.down.is_some(), fist && !touch.dragging) {
            (true, true) => Event::Cancel,
            (true, false) => Event::Up,
            (false, true) => Event::None,
            (false, false) => Event::Tap,
        }
    }

    /// The fingers are closing, which moves the fingertip although the person aims at one spot.
    fn is_closing(&self, hand: &Hand, time: f64) -> bool {
        let widest = self
            .recent(time)
            .map(|p| p.pinch)
            .fold(0.0, f32::max)
            // Farther apart than this they are just moving.
            .min(self.settings.pinch * 3.0);
        let now = hand.index_pinch();
        now < self.settings.pinch * CLOSING_FROM && widest - now > CLOSING_BY
    }

    fn recent(&self, time: f64) -> impl Iterator<Item = &Past> {
        self.history
            .iter()
            .filter(move |p| time - p.time <= LOOK_BACK)
    }

    /// Cursor position on the last frame before the fingers started to close.
    fn cursor_before_pinch(&self, time: f64) -> Vec2 {
        let widest = self.recent(time).map(|p| p.pinch).fold(0.0, f32::max);
        self.recent(time)
            .filter(|p| p.pinch >= widest * STILL_OPEN)
            .max_by(|a, b| a.time.total_cmp(&b.time))
            .map_or(self.cursor, |p| p.cursor)
    }
}

/// Moves the finger on the glass along with the hand.
fn carry(touch: &mut Touch, grip: Vec2, time: f64, dt: f64) -> Event {
    if dt <= 0.0 {
        return Event::None;
    }
    let moved = grip - touch.grab;
    let moved = Vec2::new(moved.x * touch.gain.x, moved.y * touch.gain.y);
    let mut next = clamp_unit(touch.lock + moved);
    if touch.is_sideways() {
        next.x = next.x.clamp(SIDE_EDGE, 1.0 - SIDE_EDGE);
    }
    let speed = (next - touch.finger) * (1.0 / dt as f32);
    touch.speed = touch
        .speed
        .lerp(speed, 1.0 - (-dt / SPEED_MEMORY).exp() as f32);
    touch.finger = next;
    if speed.x.abs() > SIDE_MOVING {
        touch.moved = Some((time, speed.x.signum()));
    }
    Event::Move
}

/// Moves an offset towards `new`, but never lets it grow or change its side.
fn shrink(old: f32, new: f32) -> f32 {
    if old * new <= 0.0 {
        0.0
    } else {
        old.signum() * old.abs().min(new.abs())
    }
}
