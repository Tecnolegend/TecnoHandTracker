//! Data that Kotlin hands to the UI.

use egui::{SafeAreaInsets, epaint::MarginF32};

/// System bar and cutout sizes in physical pixels, as Android reports them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsetsPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl InsetsPx {
    /// Converts to egui points.
    pub fn to_safe_area(self, pixels_per_point: f32) -> SafeAreaInsets {
        let scale = if pixels_per_point > 0.0 {
            pixels_per_point
        } else {
            1.0
        };
        let points = |px: i32| px.max(0) as f32 / scale;
        SafeAreaInsets(MarginF32 {
            left: points(self.left),
            right: points(self.right),
            top: points(self.top),
            bottom: points(self.bottom),
        })
    }
}

/// What the tracking process reported about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreStatus {
    pub version: String,
    pub pid: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insets_are_scaled_to_points() {
        let px = InsetsPx {
            left: 0,
            top: 84,
            right: 30,
            bottom: 126,
        };
        let SafeAreaInsets(m) = px.to_safe_area(3.0);
        assert_eq!((m.left, m.top, m.right, m.bottom), (0.0, 28.0, 10.0, 42.0));
    }

    #[test]
    fn bad_input_never_produces_negative_or_infinite_insets() {
        let px = InsetsPx {
            left: -5,
            top: 10,
            right: 0,
            bottom: 0,
        };
        let SafeAreaInsets(m) = px.to_safe_area(0.0);
        assert_eq!((m.left, m.top), (0.0, 10.0));
    }
}
