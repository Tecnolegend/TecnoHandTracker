//! Follows the index fingertip from one camera picture to the next by its pixels (Lucas-Kanade on
//! three sizes of the picture). Detecting the hand takes a slow phone longer than a picture lasts.
//! This takes a fraction of a millisecond, so the cursor can move with every picture at once, and
//! what the detector finds later only corrects it.

use crate::Vec2;
use crate::grain::Picture;

/// Longest side of the largest size. Pictures are halved until they fit.
const LONGEST: usize = 360;
const LEVELS: usize = 3;
/// Pictures kept, for the time detection takes.
const KEPT: usize = 12;
const RADIUS: i32 = 5;
const SIDE: usize = (2 * RADIUS + 1) as usize;
const PIXELS: usize = SIDE * SIDE;
const ROUNDS: usize = 8;
/// Following back has to end this near to the start, in pixels of the largest size.
const RETURNS: f32 = 1.2;
/// Average difference in brightness up to which it is the same spot.
const SAME: f32 = 22.0;

#[derive(Default)]
struct Level {
    bytes: Vec<u8>,
    width: usize,
    height: usize,
}

impl Level {
    fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.bytes.resize(width * height, 0);
    }

    /// Whether the patch around `p` with its edge pixels lies inside.
    fn holds(&self, p: Vec2) -> bool {
        let edge = (RADIUS + 1) as f32;
        p.x >= edge
            && p.y >= edge
            && p.x < self.width as f32 - edge - 1.0
            && p.y < self.height as f32 - edge - 1.0
    }

    /// The brightness around `p`, between the pixels.
    fn patch<const N: usize, const T: usize>(&self, p: Vec2) -> [f32; T] {
        let half = (N / 2) as f32;
        let (left, top) = (p.x - half, p.y - half);
        let (x, y) = (left as usize, top as usize);
        let (fx, fy) = (left - x as f32, top - y as f32);
        let weights = [
            (1.0 - fx) * (1.0 - fy),
            fx * (1.0 - fy),
            (1.0 - fx) * fy,
            fx * fy,
        ];
        let mut out = [0.0; T];
        for (row, line) in out.as_chunks_mut::<N>().0.iter_mut().enumerate() {
            let a = &self.bytes[(y + row) * self.width + x..][..N + 1];
            let b = &self.bytes[(y + row + 1) * self.width + x..][..N + 1];
            for i in 0..N {
                line[i] = f32::from(a[i]) * weights[0]
                    + f32::from(a[i + 1]) * weights[1]
                    + f32::from(b[i]) * weights[2]
                    + f32::from(b[i + 1]) * weights[3];
            }
        }
        out
    }
}

#[derive(Default)]
struct Shot {
    time: f64,
    levels: [Level; LEVELS],
}

impl Shot {
    /// Keeps the memory it has.
    fn clone_from(&mut self, other: &Self) {
        self.time = other.time;
        for (to, from) in self.levels.iter_mut().zip(&other.levels) {
            to.resize(from.width, from.height);
            to.bytes.copy_from_slice(&from.bytes);
        }
    }

    fn fill(&mut self, picture: Picture, step: usize, time: f64) {
        self.time = time;
        let first = &mut self.levels[0];
        first.resize(picture.width / step, picture.height / step);
        let share = (step * step) as u32;
        for (y, line) in first.bytes.chunks_exact_mut(first.width).enumerate() {
            let rows = &picture.bytes[y * step * picture.stride..];
            for (x, to) in line.iter_mut().enumerate() {
                let mut sum = 0;
                for v in 0..step {
                    for u in 0..step {
                        // Green: the sharpest and least grainy color of a camera.
                        sum += u32::from(rows[v * picture.stride + (x * step + u) * 4 + 1]);
                    }
                }
                *to = (sum / share) as u8;
            }
        }
        for i in 1..LEVELS {
            let (large, small) = self.levels.split_at_mut(i);
            let (from, to) = (&large[i - 1], &mut small[0]);
            to.resize(from.width / 2, from.height / 2);
            for (y, line) in to.bytes.chunks_exact_mut(to.width).enumerate() {
                let a = &from.bytes[2 * y * from.width..][..from.width];
                let b = &from.bytes[(2 * y + 1) * from.width..][..from.width];
                for (x, to) in line.iter_mut().enumerate() {
                    let sum = u16::from(a[2 * x])
                        + u16::from(a[2 * x + 1])
                        + u16::from(b[2 * x])
                        + u16::from(b[2 * x + 1]);
                    *to = ((sum + 2) / 4) as u8;
                }
            }
        }
    }

    /// Where the spot at `p` is in `next`, and how much it differs there.
    fn step(&self, next: &Shot, p: Vec2, guess: Vec2) -> Option<(Vec2, f32)> {
        let mut moved = guess;
        let mut differs = f32::INFINITY;
        for i in (0..LEVELS).rev() {
            let scale = 1.0 / (1 << i) as f32;
            let (from, to) = (&self.levels[i], &next.levels[i]);
            // The middle of a pixel is half a pixel in, at every size.
            let at = (p + HALF) * scale - HALF;
            if !from.holds(at) {
                if i == 0 {
                    return None;
                }
                continue;
            }
            const WIDE: usize = SIDE + 2;
            let wide = from.patch::<WIDE, { WIDE * WIDE }>(at);
            let (mut still, mut dx, mut dy) = ([0.0; PIXELS], [0.0; PIXELS], [0.0; PIXELS]);
            let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let (n, w) = (y * SIDE + x, (y + 1) * WIDE + x + 1);
                    still[n] = wide[w];
                    dx[n] = (wide[w + 1] - wide[w - 1]) * 0.5;
                    dy[n] = (wide[w + WIDE] - wide[w - WIDE]) * 0.5;
                    xx += dx[n] * dx[n];
                    xy += dx[n] * dy[n];
                    yy += dy[n] * dy[n];
                }
            }
            // A little stiffness: along an edge nothing tells how far it went.
            let soft = PIXELS as f32 * 0.5;
            let (xx, yy) = (xx + soft, yy + soft);
            let whole = xx * yy - xy * xy;
            let start = moved * scale;
            let mut go = start;
            for _ in 0..ROUNDS {
                if !to.holds(at + go) {
                    if i == 0 {
                        return None;
                    }
                    go = start;
                    break;
                }
                let now = to.patch::<SIDE, PIXELS>(at + go);
                // Lamps and shadows change the brightness of the whole patch.
                let light = now.iter().zip(&still).map(|(a, b)| a - b).sum::<f32>() / PIXELS as f32;
                let (mut bx, mut by, mut off) = (0.0, 0.0, 0.0);
                for n in 0..PIXELS {
                    let d = now[n] - still[n] - light;
                    bx += d * dx[n];
                    by += d * dy[n];
                    off += d.abs();
                }
                differs = off / PIXELS as f32;
                let turn = Vec2::new((yy * bx - xy * by) / whole, (xx * by - xy * bx) / whole);
                go = go - turn;
                if turn.length() < 0.02 {
                    break;
                }
            }
            moved = go * (1.0 / scale);
        }
        let end = p + moved;
        next.levels[0].holds(end).then_some((end, differs))
    }
}

const HALF: Vec2 = Vec2 { x: 0.5, y: 0.5 };

/// The last pictures and where the fingertip is in the newest one.
#[derive(Default)]
pub struct Follower {
    shots: [Shot; KEPT],
    /// How many pictures came in so far.
    count: usize,
    /// Pixels of the camera per pixel here.
    step: usize,
    size: (usize, usize),
    /// The tip in each picture kept, if known.
    tips: [Option<Vec2>; KEPT],
    doubted: bool,
    /// An earlier picture and where the tip was in it. A finger that hardly moves is compared with
    /// this one: going from picture to picture, the grain of dim light would add up to a drift.
    anchor: Shot,
    anchored: Option<Vec2>,
    /// Pixels of the largest size per second.
    speed: Vec2,
    /// The same between the last two findings of the detector.
    pace: Vec2,
    /// When the tip was last seen, if it is only carried on since then, as a blurred picture hid it.
    blind: Option<f64>,
    /// What the detector found last, and when.
    found: Option<(Vec2, f64)>,
}

impl Follower {
    /// Takes the next picture. Returns where the tip is in it, in pixels of the picture.
    pub fn picture(&mut self, picture: Picture, time: f64) -> Option<Vec2> {
        if self.size != (picture.width, picture.height) {
            self.size = (picture.width, picture.height);
            self.forget();
            self.count = 0;
            self.step = picture.width.max(picture.height).div_ceil(LONGEST);
        }
        let now = self.count % KEPT;
        self.shots[now].fill(picture, self.step, time);
        self.tips[now] = None;
        self.count += 1;
        if self.count > 1 {
            let before = (self.count - 2) % KEPT;
            if let Some(p) = self.tips[before] {
                self.tips[now] = self.next(before, now, p);
                self.anchor_if_moved();
            }
        }
        self.tip()
    }

    /// In the newest picture.
    pub fn tip(&self) -> Option<Vec2> {
        let newest = self.count.checked_sub(1)? % KEPT;
        self.tips[newest].map(|p| self.outside(p))
    }

    fn outside(&self, p: Vec2) -> Vec2 {
        (p + HALF) * self.step as f32
    }

    pub fn forget(&mut self) {
        self.tips = [None; KEPT];
        self.doubted = false;
        self.anchored = None;
        self.speed = Vec2::default();
        self.pace = Vec2::default();
        self.blind = None;
        self.found = None;
    }

    /// The detector found the tip at `tip`, in pixels of the picture taken at `time`. `palm` is
    /// the size of the hand in the same pixels. Returns where the tip is now.
    pub fn correct(&mut self, tip: Vec2, palm: f32, time: f64) -> Option<Vec2> {
        let kept = self.count.min(KEPT);
        let ago = (0..kept).find(|ago| {
            let shot = &self.shots[(self.count - 1 - ago) % KEPT];
            (shot.time - time).abs() < 1e-6
        });
        let Some(ago) = ago else {
            self.forget();
            return None;
        };
        let first = self.count - 1 - ago;
        let mut at = tip * (1.0 / self.step as f32) - HALF;
        let since = self.blind;
        let last = self.found.replace((at, time));
        let pace = last
            .filter(|l| (1e-3..RECENT).contains(&(time - l.1)))
            .map(|(from, then)| (at - from) * (1.0 / (time - then) as f32));
        if let Some(followed) = self.tips[first % KEPT].filter(|_| since.is_none_or(|b| time <= b))
        {
            // Following is smooth but may drift; the detector shakes but does not drift.
            let error = (at - followed).length() * self.step as f32 / palm.max(1.0);
            // The detector sometimes sees the hand somewhere else for one picture.
            // Unless it went on as in the pictures before: then the follower is the one that is wrong.
            let goes_on = last.is_some_and(|(from, then)| {
                let gap = time - then;
                let there = from + self.pace * gap as f32;
                (1e-3..RECENT).contains(&gap)
                    && at.distance(there) * (self.step as f32) < GOES_ON * palm
            });
            if error > LEAP && !goes_on && !self.doubted {
                self.doubted = true;
                self.found = last;
                return self.tip();
            }
            self.doubted = false;
            self.pace = pace.unwrap_or_default();
            let trust = (LEAST_TRUST + error / FULL_TRUST).min(1.0);
            at = followed.lerp(at, trust);
            if error < SMALL && since.is_none() && self.tip().is_some() {
                // The way since then stays as it was followed.
                let shift = at - followed;
                for n in first..self.count {
                    self.tips[n % KEPT] = self.tips[n % KEPT].map(|p| p + shift);
                }
                self.anchored = self.anchored.map(|p| p + shift);
                return self.tip();
            }
        }
        self.doubted = false;
        self.pace = pace.unwrap_or_default();
        // How fast it was then, not now.
        if let Some(pace) = pace {
            self.speed = pace;
        }
        self.blind = None;
        self.anchored = None;
        self.tips[first % KEPT] = Some(at);
        for n in first + 1..self.count {
            let (before, now) = ((n - 1) % KEPT, n % KEPT);
            self.tips[now] = self.tips[before].and_then(|p| self.next(before, now, p));
        }
        self.anchor_if_moved();
        self.tip()
    }

    fn anchor_if_moved(&mut self) {
        let newest = (self.count - 1) % KEPT;
        let tip = self.tips[newest].filter(|_| self.blind.is_none());
        let near = |a: Vec2| tip.is_some_and(|p| a.distance(p) < NEAR);
        if !self.anchored.is_some_and(near) {
            self.anchored = tip;
            if tip.is_some() {
                self.anchor.clone_from(&self.shots[newest]);
            }
        }
    }

    fn next(&mut self, before: usize, now: usize, p: Vec2) -> Option<Vec2> {
        let (a, b) = (&self.shots[before], &self.shots[now]);
        let dt = (b.time - a.time) as f32;
        let ahead = self.speed * dt;
        let fast = ahead.length() > FAST;
        let still = self
            .anchored
            .filter(|a| !fast && a.distance(p) < NEAR)
            .and_then(|a| find(&self.anchor, b, a, p - a));
        // A finger is thin: from afar only the background can be seen, which stands still. So it
        // is looked for where it should be by now.
        let found = still.or_else(|| {
            if self.blind.is_some() {
                return None; // Whatever is there may be the background.
            }
            let guesses = [ahead, Vec2::default(), ahead * 0.5, ahead * 1.6];
            let tried = if ahead.length() < 1.0 {
                1
            } else {
                guesses.len()
            };
            guesses[..tried].iter().find_map(|g| find(a, b, p, *g))
        });
        if let Some(found) = found {
            let speed = (found - p) * (1.0 / dt.max(1e-3));
            self.speed = self.speed.lerp(speed, 0.7);
            return Some(found);
        }
        let since = *self.blind.get_or_insert(a.time);
        if b.time - since > CARRY {
            return None;
        }
        self.speed = self.speed * (-dt / SLOWING).exp();
        let there = p + ahead;
        b.levels[0].holds(there).then_some(there)
    }
}

fn find(a: &Shot, b: &Shot, p: Vec2, guess: Vec2) -> Option<Vec2> {
    let (end, differs) = a.step(b, p, guess)?;
    let (back, _) = b.step(a, end, p - end)?;
    (differs < SAME && back.distance(p) < RETURNS).then_some(end)
}

/// Share of the detector's difference that always counts.
const LEAST_TRUST: f32 = 0.15;
/// Difference in palm lengths from which only the detector counts.
const FULL_TRUST: f32 = 0.1;
/// Up to this difference the detector saw the same spot of the finger.
const SMALL: f32 = 0.06;
/// A finger that goes this far in one picture is not compared with the anchor picture.
const FAST: f32 = 4.0;
/// A finger this near to its place in the anchor picture, in pixels of the largest size, hardly
/// moved.
const NEAR: f32 = 4.0;
/// The way between two findings of the detector tells the speed if they are at most this many
/// seconds apart.
const RECENT: f64 = 0.35;
/// A tip that cannot be seen is carried on for this many seconds, ever slower.
const CARRY: f64 = 0.155;
const SLOWING: f32 = 0.2;
/// A larger difference has to be seen twice.
const LEAP: f32 = 0.7;
/// Unless the finger is this near, in palm lengths, to where its last findings lead.
const GOES_ON: f32 = 0.45;

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 480;
    const H: usize = 640;

    /// Soft blobs, moved by `by` pixels, in front of a background that stands still.
    fn picture(by: Vec2) -> Vec<u8> {
        let mut out = vec![0; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let (fx, fy) = (x as f32, y as f32);
                let hand = Vec2::new(fx, fy) - by;
                let inside = hand.distance(Vec2::new(240.0, 320.0)) < 60.0;
                let v = if inside {
                    150.0 + 40.0 * (hand.x * 0.09).sin() + 40.0 * (hand.y * 0.11).cos()
                } else {
                    60.0 + 20.0 * (fx * 0.05).sin()
                };
                out[(y * W + x) * 4 + 1] = v as u8;
            }
        }
        out
    }

    fn show(f: &mut Follower, by: Vec2, time: f64) -> Option<Vec2> {
        f.picture(Picture::new(&picture(by), W, H, W * 4).unwrap(), time)
    }

    const TIP: Vec2 = Vec2::new(240.0, 320.0);

    #[test]
    fn follows_while_the_detector_is_still_busy() {
        let mut f = Follower::default();
        let at = |i: usize| Vec2::new(i as f32 * 14.0, i as f32 * -9.0);
        for i in 0..4 {
            assert_eq!(show(&mut f, at(i), i as f64), None);
        }
        // The answer for the first picture arrives after the fourth.
        let now = f.correct(TIP, 100.0, 0.0).unwrap();
        assert!(now.distance(TIP + at(3)) < 2.0, "{now:?}");
        let next = show(&mut f, at(4), 4.0).unwrap();
        assert!(next.distance(TIP + at(4)) < 2.5, "{next:?}");
    }

    #[test]
    fn small_shaking_of_the_detector_is_calmed_and_one_leap_ignored() {
        let mut f = Follower::default();
        show(&mut f, Vec2::default(), 0.0);
        f.correct(TIP, 100.0, 0.0);
        show(&mut f, Vec2::default(), 1.0);
        let off = f.correct(TIP + Vec2::new(2.0, 0.0), 100.0, 1.0).unwrap();
        assert!((0.1..1.4).contains(&off.distance(TIP)), "{off:?}");
        show(&mut f, Vec2::default(), 2.0);
        let far = TIP + Vec2::new(150.0, 0.0);
        assert!(f.correct(far, 100.0, 2.0).unwrap().distance(TIP) < 2.0);
        show(&mut f, Vec2::default(), 3.0);
        assert!(f.correct(far, 100.0, 3.0).unwrap().distance(far) < 2.0);
    }

    #[test]
    fn a_finger_that_stops_suddenly_does_not_slide_on() {
        for late in [1, 2] {
            let mut f = Follower::default();
            let at = |i: usize| Vec2::new(i.min(6) as f32 * 14.0 - 42.0, 0.0);
            for i in 0..14 {
                show(&mut f, at(i), i as f64 / 30.0);
                if let Some(seen) = i.checked_sub(late) {
                    f.correct(TIP + at(seen), 100.0, seen as f64 / 30.0);
                }
                if i > 6 {
                    let tip = f.tip().unwrap();
                    assert!(tip.distance(TIP + at(i)) < 2.0, "{late} {i} {tip:?}");
                }
            }
        }
    }

    #[test]
    fn forgets_a_finger_that_is_gone() {
        let mut f = Follower::default();
        show(&mut f, Vec2::default(), 0.0);
        f.correct(TIP, 100.0, 0.0);
        let gone = show(&mut f, Vec2::new(0.0, 900.0), 1.0);
        assert_eq!(gone, None);
        assert_eq!(f.correct(TIP, 100.0, -5.0), None);
    }

    #[test]
    fn tiny_and_changing_pictures_are_no_problem() {
        let mut f = Follower::default();
        for (i, (w, h)) in [(8, 8), (640, 480), (30, 200), (1280, 720)]
            .into_iter()
            .enumerate()
        {
            let bytes = vec![9; w * h * 4];
            let time = i as f64;
            assert_eq!(
                f.picture(Picture::new(&bytes, w, h, w * 4).unwrap(), time),
                None
            );
            f.correct(Vec2::new(-5.0, 1e9), 100.0, time);
            f.correct(Vec2::new(w as f32 / 2.0, h as f32 / 2.0), 100.0, time);
        }
    }
}
