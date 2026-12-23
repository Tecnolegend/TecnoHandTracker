//! Recognizes pinches and held hand shapes. Knows nothing about the screen.

use crate::hand::Pose;
use crate::{Action, Hand, Vec2};

/// Gestures that trigger a remappable action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Hold {
    MiddlePinch = 1,
    Palm = 2,
    Victory = 3,
    Fist = 4,
}

impl Hold {
    /// Seconds the shape has to be held.
    pub fn duration(self) -> f64 {
        match self {
            Self::MiddlePinch => 0.0,
            Self::Palm | Self::Victory => 1.0,
            Self::Fist => 2.0,
        }
    }
}

impl From<Pose> for Hold {
    fn from(pose: Pose) -> Self {
        match pose {
            Pose::Palm => Self::Palm,
            Pose::Victory => Self::Victory,
            Pose::Fist => Self::Fist,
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
    Index,
    Middle,
}

/// Opening needs clearly more distance than closing, so noise cannot flicker.
const RELEASE_RATIO: f32 = 1.5;
/// Consecutive frames before a pinch counts.
const CLOSE_FRAMES: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct PinchDetector {
    held: Option<Finger>,
    closing: u8,
}

impl PinchDetector {
    pub fn update(&mut self, hand: &Hand, threshold: f32) -> Option<Finger> {
        let (index, middle) = (hand.index_pinch(), hand.middle_pinch());
        let index_closed = index < threshold && hand.index_can_pinch();
        let middle_closed = middle < threshold && hand.middle_can_pinch();
        match self.held {
            Some(finger) => {
                let distance = if finger == Finger::Index {
                    index
                } else {
                    middle
                };
                if distance > threshold * RELEASE_RATIO {
                    *self = Self::default();
                }
            }
            None if !index_closed && !middle_closed => self.closing = 0,
            None => {
                self.closing += 1;
                if self.closing >= CLOSE_FRAMES {
                    self.held = Some(if index_closed && (index <= middle || !middle_closed) {
                        Finger::Index
                    } else {
                        Finger::Middle
                    });
                }
            }
        }
        self.held
    }
}

/// A flicker shorter than this does not restart a hold.
const GRACE: f64 = 0.15;
/// The shape has to be gone this long before the same hold can fire again.
const REARM: f64 = 0.25;
/// Moving farther than this, in palm lengths, means the hand is not being held still.
const MAX_DRIFT: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
struct Active {
    hold: Hold,
    since: f64,
    last_seen: f64,
    origin: Vec2,
    fired: bool,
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
}

impl HoldDetector {
    pub fn reset(&mut self) {
        self.active = None;
    }

    pub fn update(&mut self, hand: &Hand, wanted: Option<Hold>, time: f64) -> Option<Holding> {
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
                origin: hand.center(),
                fired: false,
            });
        }
        let a = self.active.as_mut()?;
        if wanted == Some(a.hold) {
            a.last_seen = time;
        }
        if !a.fired && hand.moved_from(a.origin) > MAX_DRIFT {
            a.origin = hand.center();
            a.since = time;
        }
        let progress = ((time - a.since) / a.hold.duration()).min(1.0) as f32;
        let fired = !a.fired && progress >= 1.0 && wanted == Some(a.hold);
        a.fired |= fired;
        Some(Holding {
            hold: a.hold,
            progress,
            fired,
        })
    }
}
