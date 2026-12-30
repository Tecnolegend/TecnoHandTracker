//! Reference hand shapes. Used by the tests and by the animated guide.
//!
//! Coordinates: wrist at the origin, y up is negative, one unit is the distance
//! from the wrist to the middle knuckle. Drawn as a mirrored right hand.

use crate::Vec2;
use crate::hand::{Hand, landmark::COUNT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Point,
    IndexPinch,
    MiddlePinch,
    RingPinch,
    Palm,
    Victory,
    Fist,
    ThumbUp,
    ThumbDown,
    Call,
    Rock,
    Three,
    Left,
    Right,
}

type Finger = [(f32, f32); 4];

const THUMB_OUT: Finger = [
    (-0.30, -0.20),
    (-0.52, -0.42),
    (-0.70, -0.62),
    (-0.86, -0.80),
];
const THUMB_IN: Finger = [
    (-0.28, -0.22),
    (-0.42, -0.50),
    (-0.30, -0.72),
    (-0.08, -0.72),
];
const INDEX_OUT: Finger = [
    (-0.28, -0.95),
    (-0.36, -1.40),
    (-0.40, -1.66),
    (-0.43, -1.90),
];
const INDEX_IN: Finger = [
    (-0.28, -0.95),
    (-0.30, -1.25),
    (-0.26, -1.00),
    (-0.24, -0.78),
];
const MIDDLE_OUT: Finger = [(0.0, -1.0), (0.0, -1.50), (0.0, -1.79), (0.0, -2.05)];
const MIDDLE_IN: Finger = [(0.0, -1.0), (0.0, -1.30), (0.0, -1.02), (0.0, -0.80)];
const RING_OUT: Finger = [(0.24, -0.93), (0.30, -1.38), (0.34, -1.65), (0.37, -1.88)];
const RING_IN: Finger = [(0.24, -0.93), (0.26, -1.22), (0.24, -0.97), (0.22, -0.76)];
const PINKY_OUT: Finger = [(0.45, -0.80), (0.57, -1.13), (0.64, -1.33), (0.70, -1.52)];
const PINKY_IN: Finger = [(0.45, -0.80), (0.49, -1.04), (0.44, -0.85), (0.40, -0.68)];

/// The average of 19,000 photographed fists.
const FIST: [Finger; 5] = [
    [
        (-0.34, -0.27),
        (-0.54, -0.71),
        (-0.43, -1.08),
        (-0.15, -1.19),
    ],
    [
        (-0.27, -1.05),
        (-0.23, -1.36),
        (-0.28, -1.03),
        (-0.29, -0.88),
    ],
    [(0.0, -1.0), (0.05, -1.27), (-0.05, -0.87), (-0.07, -0.78)],
    [(0.25, -0.90), (0.31, -1.13), (0.16, -0.75), (0.13, -0.65)],
    [(0.51, -0.77), (0.52, -0.95), (0.39, -0.70), (0.34, -0.60)],
];

const THUMB_TO_INDEX: Finger = [
    (-0.30, -0.20),
    (-0.55, -0.45),
    (-0.70, -0.75),
    (-0.72, -1.05),
];
const INDEX_TO_THUMB: Finger = [
    (-0.28, -0.95),
    (-0.46, -1.32),
    (-0.62, -1.32),
    (-0.72, -1.15),
];
const THUMB_TO_MIDDLE: Finger = [
    (-0.28, -0.22),
    (-0.48, -0.50),
    (-0.55, -0.88),
    (-0.47, -1.22),
];
/// As far out of the fist as in films of this grip.
const MIDDLE_TO_THUMB: Finger = [(0.0, -1.0), (-0.14, -1.36), (-0.34, -1.44), (-0.46, -1.32)];
const THUMB_TO_RING: Finger = [
    (-0.26, -0.22),
    (-0.40, -0.52),
    (-0.26, -0.82),
    (-0.04, -1.00),
];
const RING_TO_THUMB: Finger = [(0.24, -0.93), (0.22, -1.32), (0.10, -1.28), (-0.02, -1.10)];

/// Sideways from the palm; the whole hand is turned so that it points up.
const THUMB_ASIDE: Finger = [
    (-0.30, -0.28),
    (-0.62, -0.48),
    (-0.92, -0.56),
    (-1.22, -0.60),
];

/// The average of 28,000 photographed call signs, turned upright.
const CALL: [Finger; 5] = [
    [
        (-0.29, -0.32),
        (-0.48, -0.72),
        (-0.65, -1.02),
        (-0.87, -1.16),
    ],
    [(-0.23, -1.08), (0.16, -1.28), (0.21, -1.10), (0.12, -0.97)],
    [(0.0, -1.0), (0.38, -1.16), (0.39, -0.97), (0.30, -0.85)],
    [(0.24, -0.87), (0.58, -1.05), (0.58, -0.88), (0.48, -0.75)],
    [(0.48, -0.71), (0.75, -1.02), (0.94, -1.19), (1.08, -1.35)],
];

/// The 21 landmarks of a shape.
pub fn points(shape: Shape) -> [Vec2; COUNT] {
    let fingers = match shape {
        Shape::Point => [THUMB_OUT, INDEX_OUT, MIDDLE_IN, RING_IN, PINKY_IN],
        Shape::IndexPinch => [THUMB_TO_INDEX, INDEX_TO_THUMB, MIDDLE_IN, RING_IN, PINKY_IN],
        Shape::MiddlePinch => [
            THUMB_TO_MIDDLE,
            INDEX_OUT,
            MIDDLE_TO_THUMB,
            RING_IN,
            PINKY_IN,
        ],
        Shape::RingPinch => [
            THUMB_TO_RING,
            INDEX_OUT,
            MIDDLE_OUT,
            RING_TO_THUMB,
            PINKY_OUT,
        ],
        Shape::Palm => [THUMB_OUT, INDEX_OUT, MIDDLE_OUT, RING_OUT, PINKY_OUT],
        Shape::Victory => [THUMB_IN, INDEX_OUT, MIDDLE_OUT, RING_IN, PINKY_IN],
        Shape::Fist => FIST,
        Shape::Call => CALL,
        Shape::Rock => [THUMB_IN, INDEX_OUT, MIDDLE_IN, RING_IN, PINKY_OUT],
        Shape::Three => [THUMB_IN, INDEX_OUT, MIDDLE_OUT, RING_OUT, PINKY_IN],
        Shape::Left | Shape::Right => [THUMB_ASIDE, INDEX_OUT, MIDDLE_IN, RING_IN, PINKY_IN],
        Shape::ThumbUp | Shape::ThumbDown => [THUMB_ASIDE, INDEX_IN, MIDDLE_IN, RING_IN, PINKY_IN],
    };
    let mut out = [Vec2::default(); COUNT];
    for (f, finger) in fingers.iter().enumerate() {
        for (j, &(x, y)) in finger.iter().enumerate() {
            out[1 + f * 4 + j] = Vec2::new(x, y);
        }
    }
    match shape {
        Shape::Left => out = out.map(|p| Vec2::new(p.y + 0.7, p.x - 0.7)),
        Shape::ThumbUp | Shape::Right => out = out.map(|p| Vec2::new(-p.y - 0.7, p.x - 0.7)),
        Shape::ThumbDown => out = out.map(|p| Vec2::new(-p.y - 0.7, -p.x - 0.7)),
        _ => {}
    }
    out
}

/// A shape part way between two others, for animation and for tests.
pub fn blend(from: Shape, to: Shape, t: f32) -> [Vec2; COUNT] {
    let (a, b) = (points(from), points(to));
    std::array::from_fn(|i| a[i].lerp(b[i], t.clamp(0.0, 1.0)))
}

/// Places landmarks in a square image, with the wrist at `wrist`.
pub fn place(points: &[Vec2; COUNT], wrist: Vec2, palm: f32) -> Hand {
    let raw = points.map(|p| wrist + p * palm);
    Hand::from_camera(&raw, 1.0, 1.0, Default::default(), false)
}

pub fn hand(shape: Shape, wrist: Vec2, palm: f32) -> Hand {
    place(&points(shape), wrist, palm)
}
