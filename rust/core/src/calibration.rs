//! Turns calibration samples into settings.

use crate::{Area, Vec2, mapping::MIN_SPAN, settings::PINCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationError {
    /// The four corners are too close together or in the wrong order.
    AreaTooSmall,
    /// The open hand was not clearly wider than the pinch.
    PinchUnclear,
}

/// Corners in the order top left, top right, bottom right, bottom left.
/// Returns an area slightly inside them, so the edges are easy to reach.
pub fn area_from_corners(corners: [Vec2; 4]) -> Result<Area, CalibrationError> {
    let [tl, tr, br, bl] = corners;
    let (left, right) = ((tl.x + bl.x) / 2.0, (tr.x + br.x) / 2.0);
    let (top, bottom) = ((tl.y + tr.y) / 2.0, (bl.y + br.y) / 2.0);
    let (dx, dy) = ((right - left) * 0.04, (bottom - top) * 0.04);
    let area = Area {
        left: left + dx,
        top: top + dy,
        right: right - dx,
        bottom: bottom - dy,
    };
    let wide = area.right - area.left >= MIN_SPAN && area.bottom - area.top >= MIN_SPAN;
    if wide && area.is_valid() {
        Ok(area)
    } else {
        Err(CalibrationError::AreaTooSmall)
    }
}

/// `closed` and `open` are the measured distances of a pinch and a relaxed hand.
pub fn pinch_threshold(closed: f32, open: f32) -> Result<f32, CalibrationError> {
    if !(closed.is_finite() && open.is_finite()) || open < closed + 0.2 {
        return Err(CalibrationError::PinchUnclear);
    }
    // Nearer to the closed hand, so that a relaxed hand never clicks.
    Ok((closed + (open - closed) * 0.25).clamp(*PINCH.start(), *PINCH.end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_give_an_area_inside_them() {
        let corners =
            [(0.3, 0.2), (0.7, 0.22), (0.72, 0.58), (0.28, 0.6)].map(|(x, y)| Vec2::new(x, y));
        let a = area_from_corners(corners).unwrap();
        assert!(a.left > 0.29 && a.right < 0.71 && a.top > 0.21 && a.bottom < 0.59);
    }

    #[test]
    fn tiny_or_swapped_corners_are_refused() {
        let same = [Vec2::new(0.5, 0.5); 4];
        assert_eq!(area_from_corners(same), Err(CalibrationError::AreaTooSmall));
        let swapped =
            [(0.7, 0.2), (0.3, 0.2), (0.3, 0.6), (0.7, 0.6)].map(|(x, y)| Vec2::new(x, y));
        assert_eq!(
            area_from_corners(swapped),
            Err(CalibrationError::AreaTooSmall)
        );
    }

    #[test]
    fn pinch_threshold_sits_between_closed_and_open() {
        let t = pinch_threshold(0.12, 0.8).unwrap();
        assert!(t > 0.12 && t < 0.45);
        assert_eq!(
            pinch_threshold(0.3, 0.35),
            Err(CalibrationError::PinchUnclear)
        );
    }
}
