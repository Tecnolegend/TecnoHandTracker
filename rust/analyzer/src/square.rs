//! The turned square of a picture that a model gets to see.

use std::f32::consts::{FRAC_PI_2, PI};
use tht_core::Vec2;
use tht_core::grain::Picture;
use tht_core::landmark::COUNT;

/// In pixels of the picture. `angle` is the clockwise turn of the square.
#[derive(Clone, Copy, Debug)]
pub struct Square {
    pub middle: Vec2,
    pub side: f32,
    pub angle: f32,
}

/// The points that tell where the hand is and how large: all but the outer finger joints.
const STEADY: [usize; 12] = [0, 1, 2, 3, 5, 6, 9, 10, 13, 14, 17, 18];
/// Shares of the side and radians up to which a square stays where it is.
const SAME_PLACE: f32 = 0.03;
const SAME_SIZE: f32 = 0.06;
const SAME_ANGLE: f32 = 0.07;
/// Side of a closer look, compared to the whole picture.
const CLOSER: f32 = 0.66;
/// Shares and radians up to which the model still sees the hand well.
const FAR_OFF: f32 = 0.12;
const TURNED_OFF: f32 = 0.35;

/// The turn that brings the direction from `wrist` to `fingers` straight up.
fn upright(wrist: Vec2, fingers: Vec2) -> f32 {
    let d = fingers - wrist;
    normal(FRAC_PI_2 - (-d.y).atan2(d.x))
}

fn normal(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

fn turned(v: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

impl Square {
    /// All of the picture, turned upright.
    pub fn whole(width: usize, height: usize, turn: u8) -> Self {
        Self {
            middle: Vec2::new(width as f32, height as f32) * 0.5,
            side: width.max(height) as f32,
            angle: normal(f32::from(turn) * -FRAC_PI_2),
        }
    }

    /// A closer look at one end of the longer side of a `width` x `height` picture: -1 or 1.
    pub fn end(self, width: usize, height: usize, which: f32) -> Self {
        let by = self.side * (1.0 - CLOSER) * 0.5 * which;
        Self {
            side: self.side * CLOSER,
            ..self.moved(if width > height {
                Vec2::new(by, 0.0)
            } else {
                Vec2::new(0.0, by)
            })
        }
    }

    /// The numbers are those the models were trained with.
    pub fn around_palm(middle: Vec2, size: f32, wrist: Vec2, knuckle: Vec2) -> Self {
        let angle = upright(wrist, knuckle);
        Self {
            middle: middle + turned(Vec2::new(0.0, -0.5 * size), angle),
            side: size * 2.6,
            angle,
        }
    }

    pub fn around_hand(points: &[Vec2; COUNT]) -> Self {
        let fingers = points[6].lerp(points[14], 0.5).lerp(points[10], 0.5);
        let angle = upright(points[0], fingers);
        let (mut min, mut max) = (Vec2::new(f32::MAX, f32::MAX), Vec2::new(f32::MIN, f32::MIN));
        for i in STEADY {
            let p = turned(points[i], -angle);
            min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
            max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
        }
        let size = max - min;
        let middle = min.lerp(max, 0.5) + Vec2::new(0.0, -0.1 * size.y);
        Self {
            middle: turned(middle, angle),
            side: (size.x.max(size.y) * 2.0).max(8.0),
            angle,
        }
    }

    pub fn moved(self, by: Vec2) -> Self {
        Self {
            middle: self.middle + by,
            ..self
        }
    }

    /// Cutting out the same square again makes the model give steadier answers.
    pub fn is_nearly(&self, other: &Self) -> bool {
        self.middle.distance(other.middle) < SAME_PLACE * self.side
            && (self.side - other.side).abs() < SAME_SIZE * self.side
            && normal(self.angle - other.angle).abs() < SAME_ANGLE
    }

    /// Whether a hand that needs `other` is seen well enough in this one.
    pub fn fits(&self, other: &Self) -> bool {
        self.middle.distance(other.middle) < FAR_OFF * other.side
            && (0.7..1.45).contains(&(self.side / other.side))
            && normal(self.angle - other.angle).abs() < TURNED_OFF
    }

    /// From 0 to 1 inside the square to pixels of the picture.
    pub fn outside(&self, p: Vec2) -> Vec2 {
        self.middle + turned(p - Vec2::new(0.5, 0.5), self.angle) * self.side
    }

    /// Fills `to` with `size` x `size` RGBA pixels. Outside the picture it is black. `fine` looks
    /// at four spots per pixel, for squares much larger than `size`.
    pub fn cut(&self, picture: &Picture, size: usize, fine: bool, to: &mut [u8]) {
        const ONE: f32 = 65536.0;
        let step = self.side / size as f32;
        let (right, down) = (
            turned(Vec2::new(step, 0.0), self.angle),
            turned(Vec2::new(0.0, step), self.angle),
        );
        let fixed = |v: f32| (v * ONE) as i64;
        let (dx, dy) = (fixed(right.x), fixed(right.y));
        // Middle of the first pixel. The middle of a camera pixel is half a pixel in.
        let first = self.outside(Vec2::default()) + (right + down) * 0.5 - Vec2::new(0.5, 0.5);
        let (w, h) = (picture.width as i64, picture.height as i64);
        let spots: &[(f32, f32)] = if fine {
            &[(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)]
        } else {
            &[(0.0, 0.0)]
        };
        let shift = 16 + spots.len().trailing_zeros();
        for (row, line) in to.chunks_exact_mut(size * 4).take(size).enumerate() {
            let mut at = [(0, 0); 4];
            for (at, (u, v)) in at.iter_mut().zip(spots) {
                let p = first + down * (row as f32 + v) + right * *u;
                *at = (fixed(p.x), fixed(p.y));
            }
            let at = &mut at[..spots.len()];
            for pixel in line.as_chunks_mut::<4>().0 {
                let mut sum = [0u32; 3];
                for (x, y) in at.iter_mut() {
                    let (left, top) = (*x >> 16, *y >> 16);
                    if left >= 0 && top >= 0 && left < w - 1 && top < h - 1 {
                        let (fx, fy) = ((*x >> 8) as u32 & 255, (*y >> 8) as u32 & 255);
                        let weights = [
                            (256 - fx) * (256 - fy),
                            fx * (256 - fy),
                            (256 - fx) * fy,
                            fx * fy,
                        ];
                        let i = top as usize * picture.stride + left as usize * 4;
                        let a = &picture.bytes[i..i + 8];
                        let b = &picture.bytes[i + picture.stride..i + picture.stride + 8];
                        for c in 0..3 {
                            sum[c] += u32::from(a[c]) * weights[0]
                                + u32::from(a[c + 4]) * weights[1]
                                + u32::from(b[c]) * weights[2]
                                + u32::from(b[c + 4]) * weights[3];
                        }
                    }
                    *x += dx;
                    *y += dy;
                }
                *pixel = [
                    (sum[0] >> shift) as u8,
                    (sum[1] >> shift) as u8,
                    (sum[2] >> shift) as u8,
                    255,
                ];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red grows to the right, green downwards.
    fn slope(w: usize, h: usize) -> Vec<u8> {
        (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 7, 255]))
            .collect()
    }

    #[test]
    fn two_closer_looks_reach_both_ends() {
        for (w, h) in [(480, 640), (640, 480)] {
            let whole = Square::whole(w, h, 1);
            let (a, b) = (whole.end(w, h, -1.0), whole.end(w, h, 1.0));
            let along = |s: &Square| if w > h { s.middle.x } else { s.middle.y };
            assert!((along(&a) - a.side / 2.0).abs() < 0.5);
            assert!((along(&b) + b.side / 2.0 - 640.0).abs() < 0.5);
            assert!(along(&a) + a.side / 2.0 > along(&b) - b.side / 2.0);
        }
    }

    #[test]
    fn a_square_shows_what_is_at_its_place() {
        let bytes = slope(200, 100);
        let picture = Picture::new(&bytes, 200, 100, 800).unwrap();
        for angle in [0.0, 0.4, FRAC_PI_2, -2.0] {
            for fine in [false, true] {
                let square = Square {
                    middle: Vec2::new(90.0, 50.0),
                    side: 60.0,
                    angle,
                };
                let mut cut = vec![0; 30 * 30 * 4];
                square.cut(&picture, 30, fine, &mut cut);
                for (x, y) in [(0, 0), (29, 0), (3, 25), (15, 15)] {
                    let p = Vec2::new((x as f32 + 0.5) / 30.0, (y as f32 + 0.5) / 30.0);
                    let at = square.outside(p) - Vec2::new(0.5, 0.5);
                    let pixel = &cut[(y * 30 + x) * 4..][..4];
                    assert!((f32::from(pixel[0]) - at.x).abs() < 1.1, "{pixel:?} {at:?}");
                    assert!((f32::from(pixel[1]) - at.y).abs() < 1.1, "{pixel:?} {at:?}");
                }
            }
        }
    }

    #[test]
    fn outside_the_picture_it_is_black_and_nothing_breaks() {
        let bytes = slope(50, 40);
        let picture = Picture::new(&bytes, 50, 40, 200).unwrap();
        for (x, y, side) in [(-500.0, 9.0, 30.0), (25.0, 20.0, 4000.0), (1e9, -1e9, 1e6)] {
            let square = Square {
                middle: Vec2::new(x, y),
                side,
                angle: 0.7,
            };
            let mut cut = vec![9; 16 * 16 * 4];
            square.cut(&picture, 16, true, &mut cut);
            assert_eq!(cut[..3], [0, 0, 0]);
        }
    }

    #[test]
    fn the_whole_picture_is_turned_upright() {
        // Upright, the top left corner of the picture comes from here:
        for (turn, corner) in [
            (0, (0.0, 0.0)),
            (1, (0.0, 480.0)),
            (2, (640.0, 480.0)),
            (3, (640.0, 0.0)),
        ] {
            let square = Square::whole(640, 480, turn);
            let edge = 0.5 * 480.0 / 640.0;
            let p = if turn % 2 == 0 {
                Vec2::new(0.0, 0.5 - edge)
            } else {
                Vec2::new(0.5 - edge, 0.0)
            };
            let at = square.outside(p);
            assert!(
                at.distance(Vec2::new(corner.0, corner.1)) < 0.1,
                "{turn}: {at:?}"
            );
        }
    }

    #[test]
    fn a_hand_that_points_up_is_not_turned() {
        let mut points = [Vec2::new(100.0, 100.0); COUNT];
        points[0] = Vec2::new(100.0, 200.0);
        let square = Square::around_hand(&points);
        assert!(square.angle.abs() < 1e-3);
        assert!(square.is_nearly(&square.moved(Vec2::new(1.0, 0.0))));
        assert!(!square.is_nearly(&square.moved(Vec2::new(30.0, 0.0))));
    }
}
