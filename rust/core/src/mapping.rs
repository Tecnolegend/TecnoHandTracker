//! Turns a position in the camera image into a position on the screen.

use serde::{Deserialize, Serialize};

use crate::{Handedness, Vec2};

/// Part of the mirrored camera image that covers the whole screen, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Anything smaller would magnify tremor too much.
pub const MIN_SPAN: f32 = 0.12;

impl Area {
    /// Leaves room for the rest of the hand, which hangs below the fingertip.
    pub fn default_for(hand: Handedness) -> Self {
        let shift = match hand {
            Handedness::Right => 0.05,
            Handedness::Left => -0.05,
        };
        Self {
            left: 0.25 + shift,
            top: 0.15,
            right: 0.75 + shift,
            bottom: 0.60,
        }
    }

    pub fn is_valid(&self) -> bool {
        let edges = [self.left, self.top, self.right, self.bottom];
        edges.iter().all(|v| (0.0..=1.0).contains(v))
            && self.right - self.left >= MIN_SPAN
            && self.bottom - self.top >= MIN_SPAN
    }

    /// Screen position, 0 to 1. Not clamped, so callers can add offsets first.
    /// Sensitivity shrinks the area around its center.
    pub fn map(&self, p: Vec2, sensitivity: f32) -> Vec2 {
        let axis = |v: f32, lo: f32, hi: f32| {
            let center = (lo + hi) / 2.0;
            let span = ((hi - lo) / sensitivity).max(MIN_SPAN / 2.0);
            0.5 + (v - center) / span
        };
        Vec2::new(
            axis(p.x, self.left, self.right),
            axis(p.y, self.top, self.bottom),
        )
    }
}

pub fn clamp_unit(p: Vec2) -> Vec2 {
    Vec2::new(p.x.clamp(0.0, 1.0), p.y.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        left: 0.2,
        top: 0.2,
        right: 0.8,
        bottom: 0.6,
    };

    fn near(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn area_corners_reach_screen_corners() {
        assert!(near(
            AREA.map(Vec2::new(0.2, 0.2), 1.0),
            Vec2::new(0.0, 0.0)
        ));
        assert!(near(
            AREA.map(Vec2::new(0.8, 0.6), 1.0),
            Vec2::new(1.0, 1.0)
        ));
        assert!(near(
            AREA.map(Vec2::new(0.5, 0.4), 1.0),
            Vec2::new(0.5, 0.5)
        ));
    }

    #[test]
    fn higher_sensitivity_needs_less_movement() {
        // Twice as sensitive: half the distance from the center reaches the edge.
        assert!(near(
            AREA.map(Vec2::new(0.65, 0.5), 2.0),
            Vec2::new(1.0, 1.0)
        ));
    }

    #[test]
    fn defaults_are_valid_and_tiny_areas_are_not() {
        assert!(Area::default_for(Handedness::Left).is_valid());
        assert!(Area::default_for(Handedness::Right).is_valid());
        assert!(
            !Area {
                right: 0.25,
                ..AREA
            }
            .is_valid()
        );
        assert!(
            !Area {
                right: f32::NAN,
                ..AREA
            }
            .is_valid()
        );
    }
}
