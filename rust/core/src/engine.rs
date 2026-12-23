//! Ties everything together: one camera frame in, cursor and event out.

use crate::gesture::{Event, Finger, Hold, HoldDetector, PinchDetector};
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
/// Slower than this at the end, in short screen sides per second, content just stops.
const FLING_FROM: f32 = 0.5;
const FLING_MAX: f32 = 6.0;
/// Screen distance, in short sides, per palm length the scrolling finger moves.
const WHEEL_GAIN: f32 = 0.9;
/// Each stroke rolls on at least this fast, so it always turns a page and never clicks.
const WHEEL_FLING_FROM: f32 = 1.5;
/// The virtual finger starts at least this far from the edge it moves to.
const WHEEL_ROOM: f32 = 0.45;
/// How quickly the measured speed of a drag follows the hand.
const SPEED_MEMORY: f64 = 0.05;
/// The hand may disappear this long before the cursor hides and touches end.
const LOST_AFTER: f64 = 0.35;
/// How quickly the cursor catches up with the finger after being locked.
const CATCH_UP: f64 = 0.12;
/// Hold progress from which the cursor stands still. Pointing with an open hand looks like the
/// start of a hold, so an early stop would make the cursor stick again and again.
const FREEZE_AT: f32 = 0.6;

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
    /// Where the virtual finger is.
    finger: Vec2,
    speed: Vec2,
    down: bool,
    dragging: bool,
    /// Dragging without a long press first: the content moves and the cursor stays.
    scrolling: bool,
}

#[derive(Clone, Copy, Debug)]
struct Scroll {
    wheel: WheelDetector,
    /// Where the current stroke began.
    start: Vec2,
    finger: Vec2,
    down: bool,
}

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
    /// Distance between the shown cursor and the finger, fading after a lock.
    offset: Vec2,
    frozen: bool,
    last_seen: Option<f64>,
    last_frame: f64,
    paused: bool,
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
            offset: Vec2::default(),
            frozen: false,
            last_seen: None,
            last_frame: f64::NEG_INFINITY,
            paused: false,
        };
        engine.set_screen(width, height);
        engine
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let (cutoff, beta) = settings.filter();
        self.pointer.configure(cutoff, beta);
        self.grip.configure(cutoff, beta);
        self.settings = settings;
    }

    pub fn set_screen(&mut self, width: f32, height: f32) {
        let short = width.min(height);
        if short > 0.0 {
            self.screen = Vec2::new(width / short, height / short);
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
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
        if time <= self.last_frame {
            return self.output(Event::None);
        }
        let dt = (time - self.last_frame).min(1.0);
        self.last_frame = time;
        match hand.filter(|h| h.is_valid()) {
            Some(hand) => self.track(hand, time, dt),
            None => self.lost(time),
        }
    }

    fn output(&self, event: Event) -> Output {
        Output {
            cursor: self.cursor,
            visible: self.last_seen.is_some() && !self.paused,
            event,
            touch: self.touch.map_or(self.cursor, |t| t.finger),
            paused: self.paused,
            ..Default::default()
        }
    }

    fn lost(&mut self, time: f64) -> Output {
        if self.last_seen.is_some_and(|seen| time - seen <= LOST_AFTER) {
            return self.output(Event::None);
        }
        let touch = self.touch.map(|t| t.finger);
        let event = if self.last_seen.take().is_some() {
            self.pointer.reset();
            self.holds.reset();
            self.pinch = PinchDetector::default();
            self.offset = Vec2::default();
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
            Some(t) if t.down && t.dragging && finish_drag => Event::Up,
            Some(t) if t.down => Event::Cancel,
            _ => Event::None,
        }
    }

    fn track(&mut self, hand: &Hand, time: f64, dt: f64) -> Output {
        self.last_seen = Some(time);
        let area = self.settings.active_area();
        let map = |p| area.map(p, self.settings.sensitivity);
        let pointer = self.pointer.filter(map(hand.point(INDEX_TIP)), time);
        // Half fingertips, half knuckle, so opening or closing the fingers hardly moves it.
        let fingertips = hand.point(INDEX_TIP).lerp(hand.point(THUMB_TIP), 0.5);
        let grip_raw = map(fingertips.lerp(hand.point(INDEX_MCP), 0.5));

        // In a fist the thumb touches other fingers, which must not interrupt it as a pinch.
        let held = self.holds.held();
        let shows = |h: Hold| hand.still_shows(h.pose());
        let is_fist = !self.pinch.is_held()
            && (hand.pose() == Some(Pose::Fist) || (held == Some(Hold::Fist) && shows(Hold::Fist)));
        let finger = if is_fist {
            self.pinch = PinchDetector::default();
            None
        } else {
            self.pinch.update(hand, self.settings.pinch)
        };
        let wanted = match finger {
            Some(_) => None,
            None => hand
                .pose()
                .map(Hold::from)
                .or(held.filter(|h| shows(*h)))
                .filter(|h| self.is_active(*h)),
        };
        let holding = self.holds.update(hand, wanted, time);

        let mut event = Event::None;
        if let Some(h) = holding.filter(|h| h.fired) {
            event = self.trigger(h.hold);
        }

        let before = self.touch;
        let mut fling = Vec2::default();
        if self.paused {
            self.touch = None;
        } else if finger == Some(Finger::Index) {
            event = self.press(grip_raw, time, dt);
        } else if self.touch.is_some() {
            event = self.release(hand);
            if event == Event::Up {
                fling = before.map_or(fling, |t| self.fling(&t));
            }
        }

        let mut scrolled = None;
        if self.paused {
            self.scroll = None;
        } else if finger == Some(Finger::Middle) {
            (event, scrolled, fling) = self.wheel(hand, time);
        } else if let Some(s) = self.scroll.take().filter(|s| s.down) {
            (event, scrolled) = (Event::Cancel, Some(s.finger));
        }

        // `event` covers the frame that ends a touch: it has to end where it was.
        let frozen = self.touch.is_some()
            || event != Event::None
            || finger.is_some()
            || self.is_closing(hand, time)
            || holding.is_some_and(|h| h.progress >= FREEZE_AT);
        if frozen {
            self.frozen = true;
        } else {
            if std::mem::take(&mut self.frozen) {
                self.offset = self.cursor - clamp_unit(pointer);
            }
            self.offset = self.offset * (-dt / CATCH_UP).exp() as f32;
            self.cursor = clamp_unit(clamp_unit(pointer) + self.offset);
            self.history[self.history_next] = Past {
                time,
                cursor: self.cursor,
                pinch: hand.index_pinch(),
            };
            self.history_next = (self.history_next + 1) % HISTORY;
        }

        let open = self.settings.pinch * 2.5;
        let closing = (open - hand.index_pinch()) / (open - self.settings.pinch);
        Output {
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
            ..self.output(event)
        }
    }

    /// Thumb and middle finger are together: the index finger is a mouse wheel.
    fn wheel(&mut self, hand: &Hand, time: f64) -> (Event, Option<Vec2>, Vec2) {
        let lift = hand.index_lift();
        let mut s = self.scroll.unwrap_or(Scroll {
            wheel: WheelDetector::new(lift, time),
            start: self.cursor,
            finger: self.cursor,
            down: false,
        });
        // Further down in the content means that the finger on the glass moves up.
        let direction = if self.settings.reverse_scroll {
            1.0
        } else {
            -1.0
        };
        let on_screen = |v: f32| Vec2::new(0.0, v * direction * WHEEL_GAIN / self.screen.y);
        let mut fling = Vec2::default();
        let event = match s.wheel.update(lift, time) {
            Wheel::Still => Event::None,
            Wheel::Start(curls) => {
                let up = curls != self.settings.reverse_scroll;
                let y = if up {
                    self.cursor.y.clamp(WHEEL_ROOM, 0.9)
                } else {
                    self.cursor.y.clamp(0.1, 1.0 - WHEEL_ROOM)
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
                let size = speed.abs().clamp(from, FLING_MAX / WHEEL_GAIN);
                fling = on_screen(size.copysign(speed));
                s.down = false;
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

    fn press(&mut self, grip_raw: Vec2, time: f64, dt: f64) -> Event {
        let Some(mut touch) = self.touch else {
            self.grip.reset();
            let grab = self.grip.filter(grip_raw, time);
            let lock = self.cursor_before_pinch(time);
            self.cursor = lock;
            self.touch = Some(Touch {
                since: time,
                lock,
                grab,
                start: grab,
                finger: lock,
                speed: Vec2::default(),
                down: false,
                dragging: false,
                scrolling: false,
            });
            return Event::None;
        };
        let grip = self.grip.filter(grip_raw, time);
        let far = |v: Vec2| self.short_sides(v).length() > DRAG_SLOP;
        // A quick flick is already far away by the time the fingers would have settled.
        if !touch.dragging && time - touch.since < SETTLE && !far(grip - touch.start) {
            touch.grab = grip;
        }
        let starts_drag = !touch.dragging && (far(grip - touch.grab) || far(grip - touch.start));
        if starts_drag {
            touch.dragging = true;
            touch.scrolling = !touch.down;
            // Starts from here, or the content would jump.
            touch.grab = grip;
        }
        let moved = grip - touch.grab;
        let event = if !touch.down {
            if touch.dragging || time - touch.since >= PRESS_AFTER {
                // Always lands on the locked point; movement follows on the next frame.
                touch.down = true;
                Event::Down
            } else {
                Event::None
            }
        } else if touch.dragging && !starts_drag && !self.pinch.is_opening() {
            let next = clamp_unit(touch.lock + moved);
            let speed = (next - touch.finger) * (1.0 / dt as f32);
            touch.speed = touch
                .speed
                .lerp(speed, 1.0 - (-dt / SPEED_MEMORY).exp() as f32);
            touch.finger = next;
            if !touch.scrolling {
                self.cursor = next;
            }
            Event::Move
        } else {
            Event::None
        };
        self.touch = Some(touch);
        event
    }

    /// In units of the shorter screen side, so distances mean the same in every direction.
    fn short_sides(&self, v: Vec2) -> Vec2 {
        Vec2::new(v.x * self.screen.x, v.y * self.screen.y)
    }

    /// Letting go while moving keeps the content moving, and turns the page in apps that show
    /// one video or picture at a time.
    fn fling(&self, touch: &Touch) -> Vec2 {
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
        match (touch.down, fist && !touch.dragging) {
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
