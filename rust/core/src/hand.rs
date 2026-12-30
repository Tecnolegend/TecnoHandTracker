//! One detected hand and what its shape means.

use crate::Vec2;
use crate::shapes;

/// MediaPipe landmark numbers.
pub mod landmark {
    pub const COUNT: usize = 21;
    pub const WRIST: usize = 0;
    pub const THUMB_MCP: usize = 2;
    pub const THUMB_TIP: usize = 4;
    pub const INDEX_MCP: usize = 5;
    pub const INDEX_PIP: usize = 6;
    pub const INDEX_TIP: usize = 8;
    pub const MIDDLE_MCP: usize = 9;
    pub const MIDDLE_PIP: usize = 10;
    pub const MIDDLE_TIP: usize = 12;
    pub const RING_PIP: usize = 14;
    pub const RING_TIP: usize = 16;
    pub const PINKY_MCP: usize = 17;
    pub const PINKY_PIP: usize = 18;
    pub const PINKY_TIP: usize = 20;
}
use landmark::*;

/// Clockwise turn that makes the camera image upright.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn from_degrees(degrees: i32) -> Self {
        match degrees.rem_euclid(360) {
            90 => Self::Deg90,
            180 => Self::Deg180,
            270 => Self::Deg270,
            _ => Self::Deg0,
        }
    }

    fn apply(self, p: Vec2) -> Vec2 {
        match self {
            Self::Deg0 => p,
            Self::Deg90 => Vec2::new(1.0 - p.y, p.x),
            Self::Deg180 => Vec2::new(1.0 - p.x, 1.0 - p.y),
            Self::Deg270 => Vec2::new(p.y, 1.0 - p.x),
        }
    }

    /// From camera image coordinates to those of a `Hand`.
    pub fn upright(self, p: Vec2, mirror: bool) -> Vec2 {
        let p = self.apply(p);
        if mirror { Vec2::new(1.0 - p.x, p.y) } else { p }
    }

    fn swaps_axes(self) -> bool {
        matches!(self, Self::Deg90 | Self::Deg270)
    }
}

/// Static hand shapes that can be held to trigger an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Palm,
    Victory,
    Fist,
    ThumbUp,
    ThumbDown,
    /// Thumb and little finger stretched out, like a telephone.
    Call,
    /// Index and little finger up.
    Rock,
    /// Index, middle and ring finger up.
    Three,
    /// Thumb up, index finger to the left as the person sees it.
    Left,
    Right,
}

impl Pose {
    /// Those the network knows, in the order in which it answers, after "none of these".
    const LEARNED: [Self; 8] = [
        Self::Palm,
        Self::Victory,
        Self::Fist,
        Self::ThumbUp,
        Self::ThumbDown,
        Self::Call,
        Self::Rock,
        Self::Three,
    ];
}

/// Landmarks in upright, mirrored image coordinates, 0 to 1 on both axes.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    points: [Vec2; COUNT],
    /// Image width divided by height.
    aspect: f32,
    /// The same points in space, for judging the shape of a hand that points at the camera.
    space: Option<[[f32; 3]; COUNT]>,
    /// See [`shapes::classify`].
    shapes: [f32; shapes::CLASSES],
}

/// A fingertip this much farther from the wrist than its middle joint is straight.
const EXTENDED: f32 = 1.12;
/// The same for a finger that points, and how far its tip is above its knuckle, in palm lengths.
const POINTING: f32 = 1.2;
const POINTING_UP: f32 = 0.35;
/// An index finger raised to scroll is this far above thumb and knuckle, in palm lengths.
const RAISED: f32 = 0.45;
const RAISED_UP: f32 = 0.3;
/// Limits for a shape that is already being held.
const STILL_OPEN: f32 = 1.03;
const STILL_CURLED: f32 = 1.03;
/// Height of a raised thumb above the fingers, in palm lengths.
const THUMB_UP: f32 = 0.4;
/// For the signs left and right the index finger is at most this steep, and the thumb not more slanted
/// than that. Going on, twice as much is fine.
const LEVEL: f32 = 0.7;
const THUMB_SLANT: f32 = 1.2;
/// The least length of index finger and thumb in them, in palm lengths.
const SIDEWAYS: f32 = 0.35;
/// Depth is less exact than the image: touching fingertips measure up to this much apart.
const DEPTH_ERROR: f32 = 0.12;
/// A finger curled tighter than this cannot be pinching. When pointing, the thumb often
/// rests on the curled middle finger, which must not count.
const CAN_PINCH: f32 = 0.78;
/// Many people point with the thumb on the bent middle finger: of 158 photographed, 40. For a grip the
/// finger comes out of the fist to meet the thumb, filmed around 1.03, or the others are open.
/// Fingers that merely lie under the thumb are around 0.83, and at most 0.94 but for one.
const MEETS: f32 = 0.97;
/// With a curled index finger, filmed from 0.86.
const MEETS_CURLED: f32 = 0.88;
/// While it holds, a little less will do.
const STILL_MEETS: f32 = 0.91;
/// The fingers that do not grip are open.
const OPEN: f32 = 1.05;
/// An index finger that holds a pinch is straighter than this. In a fist it is below 0.8.
const CURLED: f32 = 0.9;
/// Middle and ring finger may be bent this much if the thumb is at the very tip.
const BENT: f32 = 0.66;
/// At the tip means that it is this much nearer than the next joints. The thumb of a pointing hand
/// rests on the side of the finger.
const AT_TIP: f32 = 0.6;

/// The network has to be this sure of a shape. Clear ones reach more than 0.95.
const SURE: f32 = 0.88;

/// A hand that points has a stretched index finger. Curling it, as for a stroke, pulls the others in too.
fn meets(finger: f32, index: f32, already: bool) -> bool {
    match (index > EXTENDED, already) {
        (true, false) => finger > MEETS,
        (true, true) => finger > STILL_MEETS,
        (false, false) => finger > MEETS_CURLED,
        (false, true) => true,
    }
}

fn length(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn palm_in_space(s: &[[f32; 3]; COUNT]) -> f32 {
    length(s[WRIST], s[MIDDLE_MCP])
        .max(length(s[INDEX_MCP], s[PINKY_MCP]) * 1.3)
        .max(1e-6)
}

impl Hand {
    /// `raw` is in camera image coordinates; `width` and `height` describe that image.
    pub fn from_camera(
        raw: &[Vec2; COUNT],
        width: f32,
        height: f32,
        rotation: Rotation,
        mirror: bool,
    ) -> Self {
        let mut points = *raw;
        for p in &mut points {
            *p = rotation.upright(*p, mirror);
        }
        let aspect = if rotation.swaps_axes() {
            height / width
        } else {
            width / height
        };
        Self {
            points,
            aspect,
            space: None,
            shapes: shapes::classify(&points.map(|p| Vec2::new(p.x * aspect, p.y))),
        }
    }

    /// Adds MediaPipe's world landmarks. Any unit and orientation will do.
    pub fn with_space(mut self, space: &[[f32; 3]; COUNT]) -> Self {
        let usable = space.iter().flatten().all(|v| v.is_finite());
        self.space = usable
            .then_some(*space)
            .filter(|s| length(s[WRIST], s[MIDDLE_MCP]) > 1e-4);
        self
    }

    pub fn is_valid(&self) -> bool {
        self.aspect.is_finite()
            && self.aspect > 0.0
            && self
                .points
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite())
            && self.palm_size() > 0.01
    }

    pub fn point(&self, index: usize) -> Vec2 {
        self.points[index]
    }

    /// Distance in units of image height, so it is the same in every direction.
    fn distance(&self, a: usize, b: usize) -> f32 {
        let d = self.points[a] - self.points[b];
        (d.x * self.aspect).hypot(d.y)
    }

    /// Stays usable when the hand tilts, because one of the two spans remains visible.
    pub fn palm_size(&self) -> f32 {
        self.distance(WRIST, MIDDLE_MCP)
            .max(self.distance(INDEX_MCP, PINKY_MCP) * 1.3)
    }

    /// Thumb to index fingertip, in palm lengths.
    pub fn index_pinch(&self) -> f32 {
        self.gap(INDEX_TIP)
    }

    /// How far the index finger is raised from the thumb, in palm lengths.
    pub fn index_lift(&self) -> f32 {
        let flat = self.distance(THUMB_TIP, INDEX_TIP) / self.palm_size();
        // In the picture the finger looks shorter when the hand tilts towards the camera.
        self.space.as_ref().map_or(flat, |s| {
            flat.max(length(s[THUMB_TIP], s[INDEX_TIP]) / palm_in_space(s))
        })
    }

    /// How far the index finger is stretched, in palm lengths, for scrolling. The way to the thumb
    /// alone is not enough: it grows again when a bent finger curls on past the thumb. How far the
    /// finger reaches beyond its knuckle keeps falling.
    pub fn index_reach(&self) -> f32 {
        let along =
            |up: Vec2, tip: Vec2| (tip.x * up.x + tip.y * up.y) / up.x.hypot(up.y).max(1e-6);
        let away = |from: usize, to: usize| {
            let d = self.points[to] - self.points[from];
            Vec2::new(d.x * self.aspect, d.y)
        };
        let flat = along(away(WRIST, INDEX_MCP), away(INDEX_MCP, INDEX_TIP)) / self.palm_size();
        let beyond = self.space.as_ref().map_or(flat, |s| {
            let up: [f32; 3] = std::array::from_fn(|c| s[INDEX_MCP][c] - s[WRIST][c]);
            let long = length(s[INDEX_MCP], s[WRIST]).max(1e-6);
            let along: f32 = (0..3)
                .map(|c| (s[INDEX_TIP][c] - s[INDEX_MCP][c]) * up[c])
                .sum();
            flat.max(along / long / palm_in_space(s))
        });
        self.index_lift() * 0.4 + beyond * 0.6
    }

    /// The thumb points up, clearly above the other fingers.
    fn thumb_is_up(&self, by: f32) -> bool {
        let top = [INDEX_PIP, INDEX_TIP, MIDDLE_PIP, MIDDLE_MCP, INDEX_MCP]
            .iter()
            .map(|i| self.points[*i].y)
            .fold(f32::INFINITY, f32::min);
        top - self.points[THUMB_TIP].y > by * self.palm_size()
    }

    /// The thumb points down, clearly below the other fingers.
    fn thumb_is_down(&self, by: f32) -> bool {
        let low = [INDEX_PIP, INDEX_TIP, MIDDLE_PIP, MIDDLE_MCP, INDEX_MCP]
            .iter()
            .map(|i| self.points[*i].y)
            .fold(f32::NEG_INFINITY, f32::max);
        self.points[THUMB_TIP].y - low > by * self.palm_size()
    }

    /// Thumb to middle fingertip, in palm lengths.
    pub fn middle_pinch(&self) -> f32 {
        self.gap(MIDDLE_TIP)
    }

    /// Thumb to ring fingertip, in palm lengths.
    pub fn ring_pinch(&self) -> f32 {
        self.gap(RING_TIP)
    }

    /// Touching fingers are close in the image and in space. The image alone is fooled when one
    /// fingertip is in front of the other; space alone is not exact enough.
    fn gap(&self, tip: usize) -> f32 {
        let flat = self.distance(THUMB_TIP, tip) / self.palm_size();
        self.space.map_or(flat, |s| {
            flat.max(length(s[THUMB_TIP], s[tip]) / palm_in_space(&s) - DEPTH_ERROR)
        })
    }

    /// Hand displacement since `origin`, in palm lengths.
    pub fn moved_from(&self, origin: Vec2) -> f32 {
        let d = self.center() - origin;
        (d.x * self.aspect).hypot(d.y) / self.palm_size()
    }

    pub fn center(&self) -> Vec2 {
        self.points[WRIST].lerp(self.points[MIDDLE_MCP], 0.5)
    }

    pub fn index_is_curled(&self) -> bool {
        self.straightness(INDEX_TIP, INDEX_PIP) < CURLED
    }

    pub fn index_can_pinch(&self) -> bool {
        self.straightness(INDEX_TIP, INDEX_PIP) > CAN_PINCH
    }

    pub fn middle_can_pinch(&self) -> bool {
        self.can_grip(MIDDLE_TIP, MIDDLE_PIP) && self.middle_meets_thumb(false)
    }

    pub fn ring_can_pinch(&self) -> bool {
        self.can_grip(RING_TIP, RING_PIP) && self.ring_meets_thumb(false)
    }

    /// The finger comes to the thumb. Otherwise the thumb only rests on it while the hand points.
    pub fn middle_meets_thumb(&self, already: bool) -> bool {
        let [index, middle, ring, little] = self.fingers();
        meets(middle, index, already) || (ring > OPEN && little > OPEN)
    }

    pub fn ring_meets_thumb(&self, already: bool) -> bool {
        let [index, middle, ring, little] = self.fingers();
        meets(ring, index, already) || (middle > OPEN && little > OPEN)
    }

    fn can_grip(&self, tip: usize, pip: usize) -> bool {
        let straight = self.straightness(tip, pip);
        let away = |joint| match &self.space {
            Some(s) => length(s[THUMB_TIP], s[joint]),
            None => self.distance(THUMB_TIP, joint),
        };
        let at_tip = || away(tip) < AT_TIP * away(tip - 1).min(away(pip));
        straight > CAN_PINCH || (straight > BENT && at_tip())
    }

    fn straightness(&self, tip: usize, pip: usize) -> f32 {
        match &self.space {
            Some(s) => length(s[tip], s[WRIST]) / length(s[pip], s[WRIST]).max(1e-6),
            None => self.distance(tip, WRIST) / self.distance(pip, WRIST).max(1e-6),
        }
    }

    fn fingers(&self) -> [f32; 4] {
        [
            self.straightness(INDEX_TIP, INDEX_PIP),
            self.straightness(MIDDLE_TIP, MIDDLE_PIP),
            self.straightness(RING_TIP, RING_PIP),
            self.straightness(PINKY_TIP, PINKY_PIP),
        ]
    }

    /// Whether a shape that was recognized is still roughly there. Much less strict than
    /// [`Self::pose`], because nobody holds a hand perfectly still for two seconds.
    pub fn still_shows(&self, pose: Pose) -> bool {
        let fingers = self.fingers();
        let open = fingers.map(|f| f > STILL_OPEN);
        let curled = fingers.map(|f| f < STILL_CURLED);
        let most = |f: [bool; 4]| f.iter().filter(|b| **b).count() >= 3;
        match pose {
            // The index finger decides: straight, the hand is pointing.
            Pose::Fist => fingers[0] < EXTENDED && most(curled),
            Pose::ThumbUp => most(curled) && self.thumb_is_up(THUMB_UP * 0.6),
            Pose::Palm => most(open),
            Pose::Victory => open[0] && open[1] && (curled[2] || curled[3]) && !most(open),
            Pose::ThumbDown => most(curled) && self.thumb_is_down(THUMB_UP * 0.6),
            // A straight index finger wants to move the cursor.
            Pose::Call => open[3] && fingers[0] < EXTENDED && (curled[1] || curled[2]),
            Pose::Rock => open[0] && open[3] && (curled[1] || curled[2]),
            Pose::Three => open[0] && open[1] && open[2] && fingers[3] < EXTENDED,
            Pose::Left | Pose::Right => {
                open[0] && curled[1] && curled[2] && self.sideways(2.0) == Some(pose)
            }
        }
    }

    /// The fingers point up. A hand that hangs down or lies on a table shows nothing on purpose.
    pub fn points_up(&self) -> bool {
        let d = self.points[MIDDLE_MCP] - self.points[WRIST];
        -d.y > (d.x * self.aspect).abs() * 0.7
    }

    /// The index finger is stretched and its tip above its knuckle. Without that nobody wants to move
    /// the cursor. A hand that already does may be less clear.
    pub fn is_pointing(&self, already: bool) -> bool {
        let (straight, above) = if already {
            (EXTENDED, 0.0)
        } else {
            (POINTING, POINTING_UP)
        };
        let up = self.points[INDEX_MCP].y - self.points[INDEX_TIP].y;
        self.straightness(INDEX_TIP, INDEX_PIP) > straight
            && up > above * self.palm_size()
            && !matches!(self.pose(), Some(Pose::Left | Pose::Right))
    }

    /// Thumb and middle or ring finger are together and the index finger is raised to scroll. It is
    /// often bent then, so it does not point.
    pub fn is_ready_to_scroll(&self, touching: f32) -> bool {
        let up = self.points[INDEX_MCP].y - self.points[INDEX_TIP].y;
        let grips = (self.middle_pinch() < touching && self.middle_can_pinch())
            || (self.ring_pinch() < touching && self.ring_can_pinch());
        grips && self.index_lift() > RAISED && up > RAISED_UP * self.palm_size()
    }

    /// How sure the network is that the hand shows this.
    fn shows(&self, pose: Pose) -> f32 {
        self.shapes[1 + pose as usize]
    }

    pub fn pose(&self) -> Option<Pose> {
        let learned = Pose::LEARNED.into_iter().find(|p| self.shows(*p) > SURE);
        learned.or_else(|| {
            let [index, middle, ring, little] = self.fingers();
            let shows = index > EXTENDED && middle < 1.0 && ring < 1.0 && little < OPEN;
            if shows { self.sideways(1.0) } else { None }
        })
    }

    /// The index finger points to a side and the thumb up. Of 1.27 million photographed hands about 1 in
    /// 14,000 looks like this by chance, not counting people who frame a picture with their fingers.
    fn sideways(&self, slack: f32) -> Option<Pose> {
        let way = |from: usize, to: usize| {
            let d = self.points[to] - self.points[from];
            Vec2::new(d.x * self.aspect, d.y)
        };
        let (index, thumb) = (way(INDEX_MCP, INDEX_TIP), way(THUMB_MCP, THUMB_TIP));
        let least = SIDEWAYS * self.palm_size();
        let long = index.length() > least && thumb.length() > least;
        let level = index.y.abs() < LEVEL * slack * index.x.abs();
        let up = thumb.x.abs() < THUMB_SLANT * slack * -thumb.y;
        (long && level && up && self.thumb_is_up(0.0)).then_some(if index.x < 0.0 {
            Pose::Left
        } else {
            Pose::Right
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{self, Shape};

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn shapes_are_told_apart() {
        let at = Vec2::new(0.5, 0.7);
        for (shape, expected) in [
            (Shape::Point, None),
            (Shape::IndexPinch, None),
            (Shape::MiddlePinch, None),
            (Shape::RingPinch, None),
            (Shape::Palm, Some(Pose::Palm)),
            (Shape::Victory, Some(Pose::Victory)),
            (Shape::Fist, Some(Pose::Fist)),
            (Shape::ThumbUp, Some(Pose::ThumbUp)),
            (Shape::ThumbDown, Some(Pose::ThumbDown)),
            (Shape::Call, Some(Pose::Call)),
            (Shape::Rock, Some(Pose::Rock)),
            (Shape::Three, Some(Pose::Three)),
            (Shape::Left, Some(Pose::Left)),
            (Shape::Right, Some(Pose::Right)),
        ] {
            assert_eq!(pose::hand(shape, at, 0.15).pose(), expected, "{shape:?}");
        }
    }

    #[test]
    fn pinch_distance_does_not_depend_on_distance_from_camera() {
        let at = Vec2::new(0.5, 0.7);
        let near = pose::hand(Shape::IndexPinch, at, 0.25).index_pinch();
        let far = pose::hand(Shape::IndexPinch, at, 0.08).index_pinch();
        assert!((near - far).abs() < 1e-3);
        assert!(near < 0.2);
        assert!(pose::hand(Shape::Point, at, 0.15).index_pinch() > 0.6);
    }

    #[test]
    fn every_camera_rotation_gives_the_same_upright_hand() {
        // The same physical corner of the scene, as each sensor orientation reports it.
        let upright = Vec2::new(0.2, 0.1);
        for (rotation, raw) in [
            (Rotation::Deg0, Vec2::new(0.2, 0.1)),
            (Rotation::Deg90, Vec2::new(0.1, 0.8)),
            (Rotation::Deg180, Vec2::new(0.8, 0.9)),
            (Rotation::Deg270, Vec2::new(0.9, 0.2)),
        ] {
            let hand = Hand::from_camera(&[raw; COUNT], 640.0, 480.0, rotation, false);
            assert!(
                close(hand.point(8), upright),
                "{rotation:?}: {:?}",
                hand.point(8)
            );
            let mirrored = Hand::from_camera(&[raw; COUNT], 640.0, 480.0, rotation, true);
            assert!(
                close(mirrored.point(8), Vec2::new(0.8, 0.1)),
                "{rotation:?}"
            );
        }
    }

    #[test]
    fn collapsed_or_broken_landmarks_are_rejected() {
        let same = [Vec2::new(0.5, 0.5); COUNT];
        assert!(!Hand::from_camera(&same, 640.0, 480.0, Rotation::Deg0, true).is_valid());
        let mut nan = same;
        nan[3].x = f32::NAN;
        assert!(!Hand::from_camera(&nan, 640.0, 480.0, Rotation::Deg0, true).is_valid());
    }
}
