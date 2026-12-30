//! Recognizes pinches and held hand shapes. Knows nothing about the screen.

use crate::hand::Pose;
use crate::{Action, Hand, Vec2};

/// Gestures that trigger a remappable action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Hold {
    ThumbUp = 1,
    Palm = 2,
    Victory = 3,
    Fist = 4,
    ThumbDown = 5,
    Call = 6,
    Rock = 7,
    Three = 8,
    Left = 9,
    Right = 10,
}

impl Hold {
    pub const ALL: [Self; 10] = [
        Self::ThumbUp,
        Self::Palm,
        Self::Victory,
        Self::Fist,
        Self::ThumbDown,
        Self::Call,
        Self::Rock,
        Self::Three,
        Self::Left,
        Self::Right,
    ];

    /// Seconds the shape has to be held.
    pub fn duration(self) -> f64 {
        match self {
            // Used all the time, so it has to be quick.
            Self::ThumbUp | Self::Left | Self::Right => 0.5,
            Self::ThumbDown | Self::Call | Self::Rock | Self::Three => 0.7,
            Self::Palm | Self::Victory => 1.0,
            Self::Fist => 2.0,
        }
    }

    pub fn pose(self) -> Pose {
        match self {
            Self::ThumbUp => Pose::ThumbUp,
            Self::Palm => Pose::Palm,
            Self::Victory => Pose::Victory,
            Self::Fist => Pose::Fist,
            Self::ThumbDown => Pose::ThumbDown,
            Self::Call => Pose::Call,
            Self::Rock => Pose::Rock,
            Self::Three => Pose::Three,
            Self::Left => Pose::Left,
            Self::Right => Pose::Right,
        }
    }
}

impl From<Pose> for Hold {
    fn from(pose: Pose) -> Self {
        match pose {
            Pose::ThumbUp => Self::ThumbUp,
            Pose::Palm => Self::Palm,
            Pose::Victory => Self::Victory,
            Pose::Fist => Self::Fist,
            Pose::ThumbDown => Self::ThumbDown,
            Pose::Call => Self::Call,
            Pose::Rock => Self::Rock,
            Pose::Three => Self::Three,
            Pose::Left => Self::Left,
            Pose::Right => Self::Right,
        }
    }
}

/// What the phone should do now. At most one per frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Event {
    #[default]
    None,
    /// Short tap at the cursor.
    Tap,
    /// A finger goes down at the cursor and stays down.
    Down,
    /// The finger that is down follows the cursor.
    Move,
    Up,
    /// Lift without clicking anything.
    Cancel,
    Trigger(Action),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finger {
    Index = 0,
    Middle = 1,
    Ring = 2,
}

/// Consecutive frames before a pinch counts, or ends.
const FRAMES: u8 = 2;
/// Opening this much, in palm lengths, ends a pinch, however tight it was. A fixed distance
/// would keep dragging until the fingers are far apart.
const OPENED_BY: f32 = 0.17;
/// A pinch always ends at this multiple of the closing distance.
const RELEASE_RATIO: f32 = 1.3;
/// At this multiple there is no doubt, so it ends at once.
const WIDE_OPEN: f32 = 1.8;
/// From here the fingers are probably opening, so a drag should stop following.
const OPENING_BY: f32 = 0.10;
/// Fingers have to close this much again before the next pinch, so noise cannot double-click.
const CLOSED_BY: f32 = 0.12;
/// How quickly the widest distance is forgotten, in seconds. Fingers that come together more
/// slowly than this belong to a hand that relaxes.
const WIDE_MEMORY: f64 = 0.8;
/// The ring finger has to be nearer to the thumb than the middle finger by this much. On a tilted
/// hand they look almost equally near, and scrolling down must never turn into scrolling up.
const CLEARLY_RING: f32 = 0.15;
/// The index finger has to be nearer to the thumb than the middle finger by this much. In a relaxed, half
/// closed hand all fingertips are near the thumb. Of real hands that grip something, 87 % passed for a click
/// without this and about 8 % with it; of pinching hands none were lost.
const CLEARLY_INDEX: f32 = 0.12;
/// While it holds, this much is enough...
const STILL_INDEX: f32 = 0.04;
/// ...and it ends after this many pictures without.
const RELAXED: u8 = 4;
/// How quickly the tightest distance is forgotten, per frame. Grip changes during a long drag.
const FORGET: f32 = 0.05;
/// The same for the index finger. Faster, and fingers that open slowly never let go.
const FORGET_INDEX: f32 = 0.004;
/// The smallest limit for the grips that scroll.
const GRIP: f32 = 0.29;

/// Middle and ring finger rarely touch the thumb as closely as the index finger that was calibrated.
pub fn grip_limit(threshold: f32) -> f32 {
    threshold.max(GRIP)
}

#[derive(Clone, Copy, Debug)]
struct Pinch {
    finger: Finger,
    tightest: f32,
    distance: f32,
    opened: u8,
    /// Pictures in a row in which the hand looked relaxed or closed.
    relaxed: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct PinchDetector {
    held: Option<Pinch>,
    closed: u8,
    /// Widest distance of each finger since the last pinch.
    widest: [f32; 3],
}

impl Default for PinchDetector {
    fn default() -> Self {
        Self {
            held: None,
            closed: 0,
            // A hand may appear with the grip for scrolling, because that alone does nothing. The
            // index finger clicks, so it has to be seen apart first.
            widest: [0.0, f32::INFINITY, f32::INFINITY],
        }
    }
}

impl PinchDetector {
    pub fn update(&mut self, hand: &Hand, threshold: f32, dt: f64) -> Option<Finger> {
        let distances = [hand.index_pinch(), hand.middle_pinch(), hand.ring_pinch()];
        if let Some(p) = &mut self.held {
            p.distance = distances[p.finger as usize];
            let is_index = p.finger == Finger::Index;
            let forget = if is_index { FORGET_INDEX } else { FORGET };
            p.tightest = p
                .distance
                .min(p.tightest + (p.distance - p.tightest) * forget);
            // The moving index finger shakes the grip of the others while scrolling.
            let (slack, threshold) = if is_index {
                (0.0, threshold)
            } else {
                (0.08, grip_limit(threshold))
            };
            let limit = (threshold * RELEASE_RATIO).min(p.tightest + OPENED_BY) + slack;
            p.opened = if p.distance > limit { p.opened + 1 } else { 0 };
            let relaxed = match p.finger {
                Finger::Index => {
                    distances[1] < distances[0] + STILL_INDEX
                        || (hand.pose() == Some(Pose::Fist) && hand.index_is_curled())
                }
                // The hand points again and the thumb rests on the finger it held.
                Finger::Middle => !hand.middle_meets_thumb(true),
                Finger::Ring => !hand.ring_meets_thumb(true),
            };
            p.relaxed = if relaxed { p.relaxed + 1 } else { 0 };
            if p.opened >= FRAMES || p.relaxed >= RELAXED || p.distance > threshold * WIDE_OPEN {
                let mut widest = distances;
                // From one scrolling finger to the other, which may have been near all along.
                if p.finger != Finger::Index {
                    widest[1] = f32::INFINITY;
                    widest[2] = f32::INFINITY;
                }
                *self = Self {
                    widest,
                    ..Self::default()
                };
            }
            return self.held.map(|p| p.finger);
        }
        for (widest, distance) in self.widest.iter_mut().zip(distances) {
            let faded = if widest.is_finite() {
                *widest + (distance - *widest) * (1.0 - (-dt / WIDE_MEMORY).exp() as f32)
            } else {
                *widest
            };
            *widest = faded.max(distance);
        }
        let limits = [threshold, grip_limit(threshold), grip_limit(threshold)];
        let closed = |i: usize| distances[i] < limits[i].min(self.widest[i] - CLOSED_BY);
        let index =
            closed(0) && hand.index_can_pinch() && distances[0] + CLEARLY_INDEX < distances[1];
        // Many people hold the ring finger down with the thumb when they show two fingers.
        let shows = hand.pose().is_some();
        let ring = !shows
            && closed(2)
            && hand.ring_can_pinch()
            && distances[2] + CLEARLY_RING < distances[1].min(distances[0]);
        let middle = !ring
            && !shows
            && closed(1)
            && hand.middle_can_pinch()
            && distances[1] + STILL_INDEX < distances[0];
        if !index && !middle && !ring {
            self.closed = 0;
            return None;
        }
        self.closed += 1;
        if self.closed < FRAMES {
            return None;
        }
        let finger = if ring {
            Finger::Ring
        } else if index {
            Finger::Index
        } else {
            Finger::Middle
        };
        let distance = distances[finger as usize];
        self.held = Some(Pinch {
            finger,
            tightest: distance,
            distance,
            opened: 0,
            relaxed: 0,
        });
        Some(finger)
    }

    /// The grip was a mistake. It counts again once the fingers have been apart.
    pub fn let_go(&mut self, hand: &Hand) {
        *self = Self {
            widest: [hand.index_pinch(), hand.middle_pinch(), hand.ring_pinch()],
            ..Self::default()
        };
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// The finger that touches the thumb.
    pub fn held(&self) -> Option<Finger> {
        self.held.map(|p| p.finger)
    }

    /// The fingers have started to let go.
    pub fn is_opening(&self) -> bool {
        self.held
            .is_some_and(|p| p.distance > p.tightest + OPENING_BY)
    }
}

/// A flicker shorter than this does not restart a hold. While paused only about 20 pictures per
/// second are checked, so this has to cover several missed ones.
const GRACE: f64 = 0.35;
/// The shape has to be gone this long before the same hold can fire again.
const REARM: f64 = 0.25;
/// Farther than this from its recent place, in palm lengths, a hand is moving, not held still.
const MAX_DRIFT: f32 = 0.22;
/// Share of the time in which the exact shape has to be seen.
const EXACT: f64 = 0.6;
/// How quickly the recent place follows, in seconds. Slow drift is normal and must not count.
const DRIFT_MEMORY: f64 = 0.5;

#[derive(Clone, Copy, Debug)]
struct Active {
    hold: Hold,
    since: f64,
    last_seen: f64,
    updated: f64,
    origin: Vec2,
    fired: bool,
    /// Time in which the exact shape was seen, not only something like it.
    exact: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HoldDetector {
    active: Option<Active>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holding {
    pub hold: Hold,
    /// 0 to 1.
    pub progress: f32,
    /// True on exactly one frame.
    pub fired: bool,
    /// It fired earlier and the hand has not changed since.
    pub done: bool,
}

impl HoldDetector {
    pub fn reset(&mut self) {
        self.active = None;
    }

    /// The shape being held, whether or not it has fired.
    pub fn held(&self) -> Option<Hold> {
        self.active.map(|a| a.hold)
    }

    /// `exact` means that `wanted` was recognized in this picture and not only assumed to go on.
    pub fn update(
        &mut self,
        hand: &Hand,
        wanted: Option<Hold>,
        exact: bool,
        time: f64,
    ) -> Option<Holding> {
        if let (Some(a), true) = (&self.active, self.active.map(|a| a.hold) != wanted) {
            let patience = if a.fired { REARM } else { GRACE };
            if time - a.last_seen > patience {
                self.active = None;
            }
        }
        if self.active.is_none() {
            let hold = wanted?;
            self.active = Some(Active {
                hold,
                since: time,
                last_seen: time,
                updated: time,
                origin: hand.center(),
                fired: false,
                exact: 0.0,
            });
        }
        let a = self.active.as_mut()?;
        let follow = 1.0 - (-(time - a.updated) / DRIFT_MEMORY).exp();
        a.origin = a.origin.lerp(hand.center(), follow as f32);
        let dt = time - a.updated;
        a.updated = time;
        if wanted == Some(a.hold) {
            a.last_seen = time;
            if exact {
                a.exact += dt;
            }
        }
        // An open hand may just be moving the cursor. A fist never is.
        if !a.fired && a.hold != Hold::Fist && hand.moved_from(a.origin) > MAX_DRIFT {
            a.origin = hand.center();
            a.since = time;
            a.exact = 0.0;
        }
        let progress = ((time - a.since) / a.hold.duration()).min(1.0) as f32;
        // Pausing does no harm, and a fist is hard to hold perfectly still.
        let sure = match a.hold {
            Hold::Fist => true,
            Hold::ThumbUp | Hold::Palm | Hold::Victory => a.exact > a.hold.duration() * EXACT,
            // Hands pass through these shapes, so they also have to be there right now.
            _ => exact && a.exact > a.hold.duration() * EXACT,
        };
        let fired = !a.fired && progress >= 1.0 && wanted == Some(a.hold) && sure;
        a.fired |= fired;
        Some(Holding {
            hold: a.hold,
            progress,
            fired,
            done: a.fired && !fired,
        })
    }
}
