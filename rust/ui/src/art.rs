//! Draws the guide's hand from the same reference shapes the gesture tests use.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use tht_core::landmark::COUNT;
use tht_core::settings::{CursorShape, CursorStyle};

use crate::theme::{ACCENT, BACKGROUND, Icon, SURFACE, TEXT};

const SKIN: Color32 = Color32::from_rgb(0xF1, 0xF1, 0xF4);
/// The part of a finger that is bent towards the camera.
const BENT: Color32 = Color32::from_rgb(0xD5, 0xD5, 0xDC);
const ASLEEP: Color32 = Color32::from_rgb(0x33, 0x33, 0x39);
const ASLEEP_BENT: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x31);

/// The panel a hand stands on. It reaches to the edges and behind the status bar, and is red
/// while the camera looks for a real hand. Returns its color.
pub fn stage(ui: &Ui, rect: Rect, lit: f32) -> (Painter, Color32) {
    let window = ui.ctx().viewport_rect();
    // The page itself ends at the status bar.
    let clipped = |to: Rect| {
        let mut painter = ui.painter().clone();
        painter.set_clip_rect(to);
        painter
    };
    let painter = clipped(window);
    let color = SURFACE.lerp_to_gamma(ACCENT, lit);
    let above = rect.top() - window.top() + 40.0;
    let wide = Rect::from_x_y_ranges(
        window.x_range(),
        rect.top() - above.max(0.0)..=rect.bottom(),
    );
    painter.rect_filled(wide, 36, color);
    let inside = wide.intersect(window);
    (clipped(inside), color)
}

/// `points` as in `tht_core::pose`. `active` fingertips are red.
pub struct HandArt {
    pub points: [tht_core::Vec2; COUNT],
    /// In palm lengths.
    pub shift: Vec2,
    pub left_handed: bool,
    pub active: &'static [usize],
    /// What is behind the hand. Fingers that overlap are kept apart with it.
    pub behind: Color32,
    /// 0 for a hand in the dark, 1 for a lit one.
    pub awake: f32,
}

/// Thickness of thumb to little finger in palm lengths, at the knuckle and at the tip.
const FINGERS: [(f32, f32); 5] = [
    (0.34, 0.25),
    (0.30, 0.235),
    (0.31, 0.24),
    (0.295, 0.225),
    (0.25, 0.195),
];

impl HandArt {
    /// `rect` holds the hand from the fingertips to the wrist, the arm goes on below it.
    /// Returns the drawn position of each landmark.
    pub fn draw(&self, painter: &Painter, rect: Rect) -> [Pos2; COUNT] {
        let palm = (rect.height() / 3.0).min(rect.width() / 2.4);
        let wrist = Pos2::new(rect.center().x, rect.top() + palm * 2.3);
        let side = if self.left_handed { -1.0 } else { 1.0 };
        let at =
            |x: f32, y: f32| wrist + Vec2::new(x * side + self.shift.x, y + self.shift.y) * palm;
        let p = self.points.map(|v| at(v.x, v.y));
        let skin = ASLEEP.lerp_to_gamma(SKIN, self.awake);
        let bent = ASLEEP_BENT.lerp_to_gamma(BENT, self.awake);

        let gap = palm * 0.05;
        // The arm runs out of the picture, in a sleeve.
        taper(
            painter,
            at(0.03, -0.1),
            at(0.03, 0.6),
            0.6 * palm,
            0.58 * palm,
            skin,
        );
        let cuff = [(-0.40, 0.24), (0.46, 0.24), (0.62, 3.0), (-0.56, 3.0)];
        let sleeve = BACKGROUND.lerp_to_gamma(TEXT, 0.2);
        painter.add(Shape::convex_polygon(
            cuff.map(|(x, y)| at(x, y)).to_vec(),
            sleeve,
            Stroke::new(gap, self.behind),
        ));
        painter.line_segment(
            [at(-0.40, 0.42), at(0.46, 0.42)],
            Stroke::new(gap * 0.6, self.behind),
        );

        let palm_outline = [
            at(-0.16, 0.0),
            p[1],
            p[5],
            p[9],
            p[13],
            p[17],
            at(0.24, 0.0),
        ];
        painter.add(Shape::convex_polygon(
            palm_outline.to_vec(),
            skin,
            Stroke::NONE,
        ));
        for i in 0..palm_outline.len() {
            let to = palm_outline[(i + 1) % palm_outline.len()];
            let width = palm * 0.28;
            taper(painter, palm_outline[i], to, width, width, skin);
        }
        // Little finger first, thumb on top.
        for f in (0..5).rev() {
            let joints: [Pos2; 4] = std::array::from_fn(|j| p[1 + f * 4 + j]);
            let folded = joints[3].distance(joints[0]) < joints[1].distance(joints[0]) * 1.25;
            let (base, tip) = FINGERS[f];
            let width = |j: usize| palm * (base + (tip - base) * j as f32 / 3.0);
            let part = |from: usize, to: usize, rim: f32, color: Color32| {
                for j in from..to {
                    let (a, b) = (width(j) + rim, width(j + 1) + rim);
                    taper(painter, joints[j], joints[j + 1], a, b, color);
                }
            };
            // The finger grows out of the palm, so the rim starts above the knuckle.
            let start = joints[0].lerp(joints[1], 0.5);
            let rim = gap * 2.0;
            taper(
                painter,
                start,
                joints[1],
                width(0) + rim,
                width(1) + rim,
                self.behind,
            );
            part(1, 3, rim, self.behind);
            if folded {
                part(0, 1, 0.0, skin);
                part(1, 3, gap * 2.0, self.behind);
                part(1, 3, 0.0, bent);
                // The knuckle belongs to both halves.
                painter.circle_filled(joints[1], width(1) / 2.0, skin);
            } else {
                part(0, 3, 0.0, skin);
            }
        }
        for &tip in self.active {
            painter.circle_filled(p[tip], palm * 0.1, ACCENT.gamma_multiply(self.awake));
        }
        p
    }
}

/// A limb that gets thinner: two round ends and what is between them.
fn taper(painter: &Painter, a: Pos2, b: Pos2, from: f32, to: f32, color: Color32) {
    painter.circle_filled(a, from / 2.0, color);
    painter.circle_filled(b, to / 2.0, color);
    let along = b - a;
    if along.length() < 0.5 {
        return;
    }
    let across = along.normalized().rot90();
    let points = vec![
        a + across * from / 2.0,
        b + across * to / 2.0,
        b - across * to / 2.0,
        a - across * from / 2.0,
    ];
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// About 24 wide, in lines of the same weight.
pub fn icon(painter: &Painter, c: Pos2, icon: Icon) {
    let line = Stroke::new(2.4, TEXT);
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let draw = |points: &[(f32, f32)]| {
        painter.line(points.iter().map(|&(x, y)| at(x, y)).collect(), line);
        for &(x, y) in points {
            painter.circle_filled(at(x, y), 1.2, TEXT);
        }
    };
    match icon {
        // A finger touches a point.
        Icon::Hand => {
            painter.circle_filled(at(0.0, -7.0), 3.4, ACCENT);
            draw(&[(-4.0, 12.0), (-4.0, -4.0)]);
            draw(&[(4.0, 12.0), (4.0, -4.0)]);
            let top = (0..=12)
                .map(|i| at(0.0, -6.0) + 6.5 * Vec2::angled(-0.35 - i as f32 * 0.204))
                .collect();
            painter.line(top, line);
        }
        Icon::Corners => {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                draw(&[
                    (x * 4.5, y * 10.0),
                    (x * 10.0, y * 10.0),
                    (x * 10.0, y * 4.5),
                ]);
            }
            painter.circle_filled(c, 3.4, ACCENT);
        }
        Icon::Sliders => {
            for (y, x) in [(-7.0, 4.0), (0.0, -5.0), (7.0, 1.0)] {
                draw(&[(-10.0, y), (10.0, y)]);
                painter.circle_filled(at(x, y), 3.4, ACCENT);
            }
        }
        // Four choices, one of them taken.
        Icon::Mode => {
            for (x, y) in [(6.0, -6.0), (-6.0, 6.0), (6.0, 6.0)] {
                painter.circle_stroke(at(x, y), 3.4, line);
            }
            painter.circle_filled(at(-6.0, -6.0), 4.6, ACCENT);
        }
        // A page with a name on it.
        Icon::Credits => {
            draw(&[
                (-8.0, -10.0),
                (8.0, -10.0),
                (8.0, 10.0),
                (-8.0, 10.0),
                (-8.0, -10.0),
            ]);
            painter.circle_filled(at(0.0, -3.5), 3.4, ACCENT);
            draw(&[(-3.5, 4.5), (3.5, 4.5)]);
        }
        Icon::Missing => {
            draw(&[(0.0, -9.0), (0.0, 2.0)]);
            painter.circle_filled(at(0.0, 8.0), 3.4, ACCENT);
        }
        Icon::Gauge => {
            let arc = (0..=20)
                .map(|i| {
                    let turn = std::f32::consts::PI * (0.85 + 1.3 * i as f32 / 20.0);
                    at(0.0, 3.0) + 10.5 * Vec2::angled(turn)
                })
                .collect();
            painter.line(arc, line);
            draw(&[(0.0, 3.0), (5.0, -3.0)]);
            painter.circle_filled(at(0.0, 3.0), 3.4, ACCENT);
        }
    }
}

/// On a red stage a red cursor could not be seen.
pub fn on_stage(style: &CursorStyle, lit: f32) -> CursorStyle {
    let mut style = *style;
    if lit > 0.5 {
        style.color = 0xFFFFFF;
    }
    style
}

/// The same shapes as `CursorView.kt` draws above other apps. `center` is the point it aims at.
pub fn cursor(painter: &Painter, center: Pos2, scale: f32, pinch: f32, style: &CursorStyle) {
    let [_, r, g, b] = style.color.to_be_bytes();
    let color = Color32::from_rgb(r, g, b);
    let scale = scale * style.size;
    let r = 13.0 * scale * (1.0 - 0.42 * pinch);
    let line = Stroke::new(3.5 * scale, color);
    // Keeps a bright cursor visible on a bright background.
    let edge = Stroke::new(6.0 * scale, Color32::from_black_alpha(0x66));
    let arms = |from: f32, to: f32, stroke: Stroke| {
        for way in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
            painter.line_segment([center + way * r * from, center + way * r * to], stroke);
        }
    };
    match style.shape {
        CursorShape::Ring => {
            painter.circle_stroke(center, r, edge);
            painter.circle_stroke(center, r, line);
            painter.circle_filled(center, 4.0 * scale, TEXT);
        }
        CursorShape::Dot => {
            painter.circle_stroke(center, r * 0.75, edge);
            painter.circle(center, r * 0.75, color, Stroke::new(2.0 * scale, TEXT));
        }
        CursorShape::Arrow => {
            let k = scale * (1.0 - 0.2 * pinch);
            let at = |(x, y): (f32, f32)| center + Vec2::new(x, y) * k;
            // Two convex parts, because egui fills only those correctly.
            let outline: Vec<_> = ARROW.iter().copied().map(at).collect();
            painter.add(Shape::closed_line(outline.clone(), edge));
            for part in [[0, 1, 2], [0, 2, 3]] {
                let points = part.map(|i| outline[i]).to_vec();
                painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
            }
            painter.add(Shape::closed_line(outline, Stroke::new(2.0 * scale, TEXT)));
        }
        CursorShape::Cross => {
            arms(0.35, 1.3, edge);
            arms(0.4, 1.25, line);
            painter.circle_filled(center, 2.0 * scale, TEXT);
        }
        CursorShape::Target => {
            painter.circle_stroke(center, r, edge);
            arms(0.6, 1.45, edge);
            painter.circle_stroke(center, r, line);
            arms(0.65, 1.4, line);
            painter.circle_filled(center, 2.0 * scale, TEXT);
        }
    }
}

/// Tip, lower left, notch, right.
const ARROW: [(f32, f32); 4] = [(0.0, 0.0), (0.0, 29.0), (7.5, 21.5), (20.0, 20.0)];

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
