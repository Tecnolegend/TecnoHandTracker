//! Draws the guide's hand from the same reference shapes the gesture tests use.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use tht_core::landmark::COUNT;

use crate::theme::{ACCENT, BACKGROUND, TEXT};

const SKIN: Color32 = Color32::from_rgb(0xE4, 0xE4, 0xE9);

/// `points` as in `tht_core::pose`. `active` fingertips are red.
pub struct HandArt {
    pub points: [tht_core::Vec2; COUNT],
    /// In palm lengths.
    pub shift: Vec2,
    pub left_handed: bool,
    pub active: &'static [usize],
}

impl HandArt {
    /// Returns the drawn position of each landmark.
    pub fn draw(&self, painter: &Painter, rect: Rect) -> [Pos2; COUNT] {
        let palm = (rect.height() / 3.5).min(rect.width() / 3.0);
        let wrist = Pos2::new(rect.center().x, rect.top() + palm * 2.9);
        let side = if self.left_handed { -1.0 } else { 1.0 };
        let at =
            |x: f32, y: f32| wrist + Vec2::new(x * side + self.shift.x, y + self.shift.y) * palm;
        let p = self.points.map(|v| at(v.x, v.y));

        let finger = palm * 0.28;
        let gap = palm * 0.045;
        // The arm runs out of the picture.
        thick(painter, &[at(0.03, -0.1), at(0.03, 2.0)], palm * 0.56, SKIN);
        let palm_outline = [
            at(-0.18, 0.0),
            p[1],
            p[5],
            p[9],
            p[13],
            p[17],
            at(0.26, 0.0),
        ];
        painter.add(Shape::convex_polygon(
            palm_outline.to_vec(),
            SKIN,
            Stroke::NONE,
        ));
        for i in 0..palm_outline.len() {
            let edge = [palm_outline[i], palm_outline[(i + 1) % palm_outline.len()]];
            thick(painter, &edge, finger, SKIN);
        }
        // Little finger first, thumb on top. A dark rim separates what overlaps.
        for f in (0..5).rev() {
            let joints = &p[1 + f * 4..5 + f * 4];
            let folded = joints[3].distance(joints[0]) < joints[1].distance(joints[0]) * 1.25;
            thick(painter, joints, finger + gap * 2.0, BACKGROUND);
            // The finger grows out of the palm, so there is no rim at its base.
            painter.circle_filled(joints[0], finger / 2.0 + gap * 1.3, SKIN);
            if folded {
                thick(painter, &joints[..2], finger, SKIN);
                thick(painter, &joints[1..], finger + gap * 2.0, BACKGROUND);
                thick(painter, &joints[1..], finger, SKIN);
            } else {
                thick(painter, joints, finger, SKIN);
            }
        }
        for &tip in self.active {
            painter.circle_filled(p[tip], finger * 0.36, ACCENT);
        }
        p
    }
}

/// Separate segments, because one line has spikes where a finger folds back.
fn thick(painter: &Painter, line: &[Pos2], width: f32, color: Color32) {
    for pair in line.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(width, color));
    }
    for &p in line {
        painter.circle_filled(p, width / 2.0, color);
    }
}

/// The cursor as it looks above other apps.
pub fn cursor(painter: &Painter, center: Pos2, scale: f32, pinch: f32) {
    let r = 13.0 * scale * (1.0 - 0.42 * pinch);
    painter.circle_stroke(center, r, Stroke::new(3.5 * scale, ACCENT));
    painter.circle_filled(center, 4.0 * scale, TEXT);
}

pub fn progress_ring(painter: &Painter, center: Pos2, radius: f32, progress: f32, color: Color32) {
    if progress <= 0.0 {
        return;
    }
    let steps = 48;
    let end = std::f32::consts::TAU * progress.min(1.0);
    let line = (0..=steps)
        .map(|i| {
            center
                + radius * Vec2::angled(end * i as f32 / steps as f32 - std::f32::consts::FRAC_PI_2)
        })
        .collect();
    painter.line(line, Stroke::new(4.5, color));
}

pub fn check_mark(painter: &Painter, center: Pos2, size: f32) {
    painter.circle_filled(center, size, ACCENT);
    let at = |x: f32, y: f32| center + Vec2::new(x, y) * size;
    painter.line(
        vec![at(-0.42, 0.02), at(-0.1, 0.34), at(0.45, -0.3)],
        Stroke::new(size * 0.18, TEXT),
    );
}
