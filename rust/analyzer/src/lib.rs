//! The Tecno Analyzer. Finds a hand in a camera picture and marks 21 points on it. Takes the place of MediaPipe's
//! pipeline and uses its two models: one looks for a palm anywhere in the picture, the other marks
//! the points in a square around the hand. While the hand stays in view only the second one runs.
//!
//! What this does differently: the second model works with 8-bit numbers, grain is averaged
//! away around the hand, the square moves ahead with the hand and rests while the hand rests, and the
//! caller decides about threads.

pub mod cores;
mod litert;
pub mod package;
mod square;

use litert::Model;
pub use litert::Runtime;
use square::Square;
use std::sync::Arc;
use tht_core::Vec2;
use tht_core::grain::{Cleaner, Picture};
use tht_core::landmark::COUNT;

/// The first model, trained further by us for poor light, see `training/finder`.
const DARK_FINDER: &[u8] = include_bytes!("dark_finder.tflite");
/// Side of the picture the first model takes. The second one says it itself.
const FINDER: usize = 192;
/// Palm positions the first model judges.
const PLACES: usize = 2016;
const PER_PLACE: usize = 18;
/// How sure the models have to be.
const PALM: f32 = 0.5;
/// Lower, ears and cheeks pass for hands. Higher, hands in dim light are missed.
const HAND: f32 = 0.7;
/// Once found, a hand is given up a little later than it is taken for one.
const STILL_HAND: f32 = 0.35;
/// The points come in pixels of a picture this large, whatever the model takes.
const SCALE: f32 = 224.0;
/// Camera pixels per pixel of the model from which several are averaged, which also removes grain.
const FINE: f32 = 1.25;
/// The square is not moved ahead over longer gaps, in seconds.
const AHEAD: f64 = 0.25;

/// A hand in the picture as the camera delivers it.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// 0 to 1 from the left and from the top.
    pub points: [Vec2; COUNT],
    /// In meters, from the middle of the hand.
    pub world: [[f32; 3]; COUNT],
    pub sure: f32,
}

pub struct Analyzer {
    finder: Model,
    /// The same network, trained further for poor light.
    dark_finder: Model,
    points: Model,
    /// Side of the picture the second model takes.
    side: usize,
    /// Where the hand should be in the next picture.
    square: Option<Square>,
    /// The middle of the hand in the last picture, when, and its speed in pixels per second.
    last: Option<(Vec2, f64, Vec2)>,
    /// Pictures in a row in which a hand was looked for in vain.
    missed: usize,
    centers: Vec<Vec2>,
    cleaner: Cleaner,
    /// Brighter shadows, see [`lifted`].
    lift: [u8; 256],
    cut: Vec<u8>,
    clean: Vec<u8>,
    grain: f32,
    looks: u32,
}

impl Analyzer {
    pub fn new(
        runtime: &Arc<Runtime>,
        finder: &[u8],
        points: &[u8],
        threads: usize,
    ) -> Result<Self, String> {
        let side =
            package::picture_side(points).ok_or("the model does not take a square picture")?;
        let (f, p) = (FINDER as i32, side as i32);
        let places = PLACES as i32;
        let marks = COUNT as i32 * 3;
        let largest = side.max(FINDER);
        Ok(Self {
            finder: Model::new(
                runtime,
                finder,
                threads,
                &[1, f, f, 3],
                &[&[1, places, PER_PLACE as i32], &[1, places, 1]],
            )?,
            dark_finder: Model::new(
                runtime,
                DARK_FINDER,
                threads,
                &[1, f, f, 3],
                &[&[1, places, PER_PLACE as i32], &[1, places, 1]],
            )?,
            points: Model::new(
                runtime,
                points,
                threads,
                &[1, p, p, 3],
                &[&[1, marks], &[1, 1], &[1, 1], &[1, marks]],
            )?,
            side,
            square: None,
            last: None,
            missed: 0,
            centers: places_of_palms(),
            cleaner: Cleaner::new(),
            lift: std::array::from_fn(|v| lifted(v as u8)),
            cut: vec![0; largest * largest * 4],
            clean: vec![0; largest * largest * 4],
            grain: 0.0,
            looks: 0,
        })
    }

    /// Grain in what the model saw of the last picture.
    pub fn grain(&self) -> f32 {
        self.grain
    }

    /// How often a model ran for the last picture. Each time takes about as long.
    pub fn looks(&self) -> u32 {
        self.looks
    }

    /// The next picture shows something else.
    pub fn forget(&mut self) {
        self.square = None;
        self.last = None;
        self.missed = 0;
    }

    /// `turn` is the clockwise turn in quarters that makes the picture upright. `time` is in
    /// seconds.
    pub fn find(&mut self, picture: Picture, turn: u8, time: f64) -> Result<Option<Found>, String> {
        self.looks = 0;
        if let Some(square) = self.square.take() {
            let ahead = self.last.map_or(Vec2::default(), |(_, then, speed)| {
                let gap = time - then;
                if (0.0..AHEAD).contains(&gap) {
                    speed * gap as f32
                } else {
                    Vec2::default()
                }
            });
            let square = square.moved(ahead);
            let before = self.last;
            if let Some(found) = self.mark(&picture, square, STILL_HAND, time)? {
                match self.square {
                    // It moved too far to be cut out well. A second look costs less than a jump.
                    Some(better) if !square.fits(&better) => {
                        self.last = before;
                        if let Some(found) = self.mark(&picture, better, HAND, time)? {
                            return Ok(Some(found));
                        }
                    }
                    _ => return Ok(Some(found)),
                }
            }
        }
        self.last = None;
        match self.look_for_palm(&picture, turn)? {
            Some(square) => {
                let found = self.mark(&picture, square, HAND, time)?;
                self.missed = if found.is_some() { 0 } else { self.missed + 1 };
                Ok(found)
            }
            None => {
                self.missed += 1;
                Ok(None)
            }
        }
    }

    fn look_for_palm(&mut self, picture: &Picture, turn: u8) -> Result<Option<Square>, String> {
        let whole = Square::whole(picture.width, picture.height, turn);
        // A small hand far away is too small in the whole picture. Every other picture without a hand
        // is looked at closer, one end after the other.
        let square = match self.missed % 4 {
            1 => whole.end(picture.width, picture.height, -1.0),
            3 => whole.end(picture.width, picture.height, 1.0),
            _ => whole,
        };
        let size = FINDER * FINDER * 4;
        square.cut(picture, FINDER, true, &mut self.cut);
        let cut = Picture::new(&self.cut, FINDER, FINDER, FINDER * 4).expect("right size");
        self.grain = self.cleaner.clean(cut, &mut self.clean[..size]);
        // A hand in front of a window or at night is nearly black. The other look at the whole picture
        // has bright shadows and a finder that knows them. The first look stays as it is: in good
        // light the original finder sees more unusual hands.
        let finder = if self.missed % 4 == 2 {
            for v in &mut self.clean[..size] {
                *v = self.lift[usize::from(*v)];
            }
            &mut self.dark_finder
        } else {
            &mut self.finder
        };
        fill(finder.input(), &self.clean[..size]);
        self.looks += 1;
        finder.run()?;
        let (places, scores) = (finder.output(0), finder.output(1));
        let limit = -(1.0 / PALM - 1.0f32).ln();
        let mut best = (limit, None);
        for (i, score) in scores.iter().enumerate() {
            if *score > best.0 {
                best = (*score, Some(i));
            }
        }
        let Some(best) = best.1 else { return Ok(None) };
        // Neighbours that see the same palm decide together, the surer the more.
        let place = |i: usize| {
            let raw = &places[i * PER_PLACE..][..PER_PLACE];
            let center = self.centers[i];
            let at = |n: usize| Vec2::new(raw[n], raw[n + 1]) * (1.0 / FINDER as f32) + center;
            let size = Vec2::new(raw[2], raw[3]) * (1.0 / FINDER as f32);
            // Middle, size, wrist and the knuckle of the middle finger.
            [at(0), size, at(4), at(8)]
        };
        let first = place(best);
        let mut sum = [Vec2::default(); 4];
        let mut weight = 0.0;
        for (i, score) in scores.iter().enumerate().filter(|s| *s.1 > limit) {
            let other = place(i);
            if overlap(first, other) > 0.3 {
                let w = 1.0 / (1.0 + (-score).exp());
                weight += w;
                for (sum, v) in sum.iter_mut().zip(other) {
                    *sum = *sum + v * w;
                }
            }
        }
        let [middle, size, wrist, knuckle] = sum.map(|v| v * (1.0 / weight));
        let out = |p: Vec2| square.outside(p);
        Ok(Some(Square::around_palm(
            out(middle),
            size.x.max(size.y) * square.side,
            out(wrist),
            out(knuckle),
        )))
    }

    fn mark(
        &mut self,
        picture: &Picture,
        square: Square,
        limit: f32,
        time: f64,
    ) -> Result<Option<Found>, String> {
        square.cut(
            picture,
            self.side,
            square.side > FINE * self.side as f32,
            &mut self.cut,
        );
        let cut = &self.cut[..self.side * self.side * 4];
        let cut = Picture::new(cut, self.side, self.side, self.side * 4).expect("right size");
        // Cleaning would blur the fingertip more than the grain that averaging leaves disturbs.
        self.grain = cut.grain();
        fill(self.points.input(), &self.cut);
        self.looks += 1;
        self.points.run()?;
        let sure = self.points.output(1)[0];
        if sure.is_nan() || sure < limit {
            return Ok(None);
        }
        let marks = self.points.output(0).as_chunks::<3>().0;
        let world = self.points.output(3).as_chunks::<3>().0;
        let at: [Vec2; COUNT] = std::array::from_fn(|i| {
            square.outside(Vec2::new(marks[i][0], marks[i][1]) * (1.0 / SCALE))
        });
        if at.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Ok(None);
        }
        let next = Square::around_hand(&at);
        let speed = match self.last {
            Some((from, then, _)) if (1e-4..AHEAD).contains(&(time - then)) => {
                (next.middle - from) * (1.0 / (time - then) as f32)
            }
            _ => Vec2::default(),
        };
        self.last = Some((next.middle, time, speed));
        self.square = Some(if square.is_nearly(&next) {
            square
        } else {
            next
        });
        let size = Vec2::new(1.0 / picture.width as f32, 1.0 / picture.height as f32);
        let (sin, cos) = square.angle.sin_cos();
        Ok(Some(Found {
            points: at.map(|p| Vec2::new(p.x * size.x, p.y * size.y)),
            world: std::array::from_fn(|i| {
                let [x, y, z] = world[i];
                [x * cos - y * sin, x * sin + y * cos, z]
            }),
            sure,
        }))
    }
}

/// Shows what is in the shadows: black stays black and white white, a quarter becomes a half.
fn lifted(v: u8) -> u8 {
    (f32::from(v) * 255.0).sqrt() as u8
}

/// From bytes to 0 to 1, without the unused fourth one.
fn fill(input: &mut [f32], cut: &[u8]) {
    for (to, from) in input
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(cut.as_chunks::<4>().0)
    {
        for i in 0..3 {
            to[i] = f32::from(from[i]) * (1.0 / 255.0);
        }
    }
}

/// The middles of the places the finder judges: two for each of 24x24, then six for each of 12x12.
fn places_of_palms() -> Vec<Vec2> {
    let mut out = Vec::with_capacity(PLACES);
    for (side, each) in [(24, 2), (12, 6)] {
        for i in 0..side * side * each {
            let at = |n: usize| (n as f32 + 0.5) / side as f32;
            out.push(Vec2::new(at(i / each % side), at(i / each / side)));
        }
    }
    out
}

/// Shared area of two boxes given by middle and size, as a part of their common area.
fn overlap([a, asize, ..]: [Vec2; 4], [b, bsize, ..]: [Vec2; 4]) -> f32 {
    let along = |a: f32, asize: f32, b: f32, bsize: f32| {
        ((a + asize / 2.0).min(b + bsize / 2.0) - (a - asize / 2.0).max(b - bsize / 2.0)).max(0.0)
    };
    let both = along(a.x, asize.x, b.x, bsize.x) * along(a.y, asize.y, b.y, bsize.y);
    both / (asize.x * asize.y + bsize.x * bsize.y - both).max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shadows_are_lifted() {
        assert_eq!((lifted(0), lifted(255)), (0, 255));
        assert_eq!(lifted(64), 127);
        assert!((1..=255).all(|v| lifted(v) >= v && lifted(v) >= lifted(v - 1)));
    }
}
