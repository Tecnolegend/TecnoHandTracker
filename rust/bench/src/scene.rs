//! Draws the camera pictures of the benchmark: a photographed hand in front of a cluttered
//! background, with motion blur and the grain of poor light. The true place of every point of the
//! hand is known. The same scene always gives the same pictures.

use tht_core::Vec2;
use tht_core::landmark::{COUNT, INDEX_PIP, INDEX_TIP};

pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 640;
pub const FPS: f64 = 30.0;

const HAND_WIDTH: usize = 200;
const HAND_HEIGHT: usize = 260;
/// Palm length in the photos.
const PALM: f32 = 90.0;
const PIXELS: usize = HAND_WIDTH * HAND_HEIGHT * 4;
/// Four hands: the pixels with their opacity, then x and y of every point. See `sprites.py`.
static HANDS: &[u8; (PIXELS + COUNT * 8) * 4] = include_bytes!("../hands.bin");
/// Times at which the open shutter is looked at, as parts of the time between two pictures.
const SHUTTER: [f32; 3] = [-0.25, 0.0, 0.25];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Point,
    Victory,
    Fist,
    ThumbUp,
}

#[derive(Clone, Copy)]
pub enum Move {
    Still,
    /// How far in pixels, and how fast in turns per second.
    Wave(f32, f32),
    /// From one place to the next, with rests, like someone who chooses apps.
    Icons,
    /// Where [`Painter::put`] says. For the tasks, where the hand answers to the cursor.
    Free,
}

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    pub shape: Shape,
    pub moves: Move,
    /// 1 is a bright room.
    pub light: f32,
    /// Palm length in pixels.
    pub palm: f32,
    pub extra: Extra,
    pub pictures: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    None,
    /// Large shapes in the color of skin behind the hand.
    Skin,
    /// A lamp that changes its brightness ten times a second.
    Flicker,
    /// Turns and comes closer all the time.
    Turning,
    /// Gone every other second.
    ComesAndGoes,
    /// Never there.
    Nobody,
    /// The phone stands on a table that shakes.
    Shaking,
    /// A bright window behind a hand in the shade.
    Window,
    /// Somebody else's fist farther back.
    OtherHand,
    /// Something dark moves in front of the fingers, again and again.
    Covered,
    /// Partly outside the picture.
    Edge,
    /// The lamp goes off and on, and the camera needs a moment to follow.
    Lamp,
    /// Skin color behind, the phone shakes and the hand turns.
    Everything,
}

const fn scene(name: &'static str, moves: Move, light: f32, palm: f32, extra: Extra) -> Scene {
    Scene {
        name,
        shape: Shape::Point,
        moves,
        light,
        palm,
        extra,
        pictures: 120,
    }
}

const fn held(name: &'static str, shape: Shape, light: f32) -> Scene {
    // A little longer than the longest gesture has to be held.
    Scene {
        name,
        shape,
        moves: Move::Still,
        light,
        palm: 100.0,
        extra: Extra::None,
        pictures: 90,
    }
}

/// The first scenes are the first version of the benchmark. They never change, so old results stay comparable.
pub const BASIC: usize = 17;
/// Then come the hard ones, and at the end the tasks.
pub const HARD: usize = 20;

/// A sign that has to be recognized within three seconds.
const fn sign(name: &'static str, shape: Shape, light: f32, palm: f32, extra: Extra) -> Scene {
    Scene {
        name,
        shape,
        moves: Move::Still,
        light,
        palm,
        extra,
        pictures: 90,
    }
}

const fn task(name: &'static str, light: f32, palm: f32, extra: Extra) -> Scene {
    Scene {
        name,
        shape: Shape::Point,
        moves: Move::Free,
        light,
        palm,
        extra,
        pictures: 450,
    }
}

pub const SCENES: [Scene; 42] = [
    scene("Held still", Move::Still, 1.0, 100.0, Extra::None),
    scene("Slow", Move::Wave(50.0, 0.3), 1.0, 100.0, Extra::None),
    scene("Waving", Move::Wave(90.0, 0.55), 1.0, 100.0, Extra::None),
    scene(
        "Fast waving",
        Move::Wave(110.0, 1.1),
        1.0,
        100.0,
        Extra::None,
    ),
    scene("Icon to icon", Move::Icons, 1.0, 100.0, Extra::None),
    scene("Still, dim", Move::Still, 0.1, 100.0, Extra::None),
    scene(
        "Waving, dim",
        Move::Wave(90.0, 0.55),
        0.1,
        100.0,
        Extra::None,
    ),
    scene(
        "Waving, dark",
        Move::Wave(90.0, 0.55),
        0.03,
        100.0,
        Extra::None,
    ),
    scene("Far away", Move::Wave(70.0, 0.5), 1.0, 45.0, Extra::None),
    scene("Very close", Move::Wave(80.0, 0.5), 1.0, 190.0, Extra::None),
    scene(
        "Skin color behind",
        Move::Wave(90.0, 0.5),
        0.5,
        90.0,
        Extra::Skin,
    ),
    scene(
        "Flickering lamp",
        Move::Wave(90.0, 0.5),
        0.6,
        100.0,
        Extra::Flicker,
    ),
    scene("Turning", Move::Wave(60.0, 0.4), 1.0, 90.0, Extra::Turning),
    scene(
        "Comes and goes",
        Move::Wave(60.0, 0.4),
        1.0,
        100.0,
        Extra::ComesAndGoes,
    ),
    scene("Nobody there", Move::Still, 0.3, 100.0, Extra::Nobody),
    held("Two fingers, dim", Shape::Victory, 0.15),
    held("Thumb up, dim", Shape::ThumbUp, 0.15),
    scene(
        "Far and dim",
        Move::Wave(60.0, 0.6),
        0.08,
        45.0,
        Extra::None,
    ),
    scene(
        "Nearly night",
        Move::Wave(80.0, 0.5),
        0.02,
        100.0,
        Extra::None,
    ),
    scene("Very fast", Move::Wave(130.0, 1.6), 1.0, 100.0, Extra::None),
    scene(
        "Fast and dim",
        Move::Wave(110.0, 1.1),
        0.1,
        100.0,
        Extra::None,
    ),
    scene(
        "Shaking phone",
        Move::Wave(80.0, 0.5),
        0.7,
        90.0,
        Extra::Shaking,
    ),
    scene(
        "Window behind",
        Move::Wave(90.0, 0.5),
        0.6,
        90.0,
        Extra::Window,
    ),
    scene(
        "Another hand",
        Move::Wave(80.0, 0.5),
        0.7,
        90.0,
        Extra::OtherHand,
    ),
    scene(
        "Partly covered",
        Move::Wave(60.0, 0.4),
        0.7,
        100.0,
        Extra::Covered,
    ),
    scene(
        "At the edge",
        Move::Wave(60.0, 0.4),
        0.7,
        100.0,
        Extra::Edge,
    ),
    scene(
        "Lamp off and on",
        Move::Wave(80.0, 0.5),
        1.0,
        90.0,
        Extra::Lamp,
    ),
    scene("Small and quick", Move::Icons, 0.4, 50.0, Extra::None),
    scene(
        "Everything at once",
        Move::Wave(80.0, 0.8),
        0.12,
        75.0,
        Extra::Everything,
    ),
    sign("V, far away", Shape::Victory, 0.6, 42.0, Extra::Skin),
    sign("V, nearly night", Shape::Victory, 0.03, 100.0, Extra::None),
    sign(
        "V, shaking phone",
        Shape::Victory,
        0.5,
        80.0,
        Extra::Shaking,
    ),
    sign("Fist, far and dim", Shape::Fist, 0.15, 48.0, Extra::None),
    sign("Fist, window behind", Shape::Fist, 0.6, 90.0, Extra::Window),
    sign("Fist, turning", Shape::Fist, 0.5, 80.0, Extra::Everything),
    sign("Thumb up, far away", Shape::ThumbUp, 0.6, 45.0, Extra::Skin),
    sign(
        "Thumb up, another hand",
        Shape::ThumbUp,
        0.4,
        80.0,
        Extra::OtherHand,
    ),
    task("Tap icons", 1.0, 100.0, Extra::None),
    task("Tap small buttons", 1.0, 100.0, Extra::None),
    task("Tap small buttons, dim", 0.05, 90.0, Extra::None),
    task("Tap small buttons, far", 0.4, 50.0, Extra::Skin),
    task("Tap icons, shaking phone", 0.3, 70.0, Extra::Shaking),
];

pub(crate) struct Random(u32);

impl Random {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub(crate) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next() >> 8) as f32 / (1 << 24) as f32
    }
}

/// Where the hand is at one moment.
struct Place {
    middle: Vec2,
    scale: f32,
    angle: f32,
}

pub struct Painter {
    scene: Scene,
    background: Vec<u8>,
    sharp: Vec<u16>,
    /// 256 brightnesses times 256 steps of grain.
    grain: Vec<u8>,
    grain_light: f32,
    random: Random,
    stops: Vec<Vec2>,
    points: [Vec2; COUNT],
    /// Where the index fingertip was in each picture, for [`Move::Free`].
    way: Vec<Vec2>,
    /// The background as a shaking camera sees it.
    moved: Vec<u8>,
    /// How bright the camera thinks it is.
    exposed_for: f32,
}

impl Painter {
    pub fn new(scene: Scene) -> Self {
        let mut random = Random(0x1234_5678);
        let stops = (0..12)
            .map(|_| Vec2::new(random.between(-100.0, 100.0), random.between(-90.0, 90.0)))
            .collect();
        Self {
            background: background(&mut random, scene.extra),
            scene,
            sharp: vec![0; WIDTH * HEIGHT * 3],
            grain: vec![0; 256 * 256],
            grain_light: 0.0,
            random,
            stops,
            way: Vec::new(),
            moved: Vec::new(),
            exposed_for: scene.light,
            points: std::array::from_fn(|i| {
                let at = (PIXELS + COUNT * 8) * scene.shape as usize + PIXELS + i * 8;
                let read = |at: usize| {
                    f32::from_le_bytes([HANDS[at], HANDS[at + 1], HANDS[at + 2], HANDS[at + 3]])
                };
                Vec2::new(read(at), read(at + 4))
            }),
        }
    }

    /// Puts the index fingertip there in the next picture, in pixels. For [`Move::Free`].
    pub fn put(&mut self, tip: Vec2) {
        self.way.push(tip);
    }

    fn tip_from_middle(&self) -> Vec2 {
        let half = Vec2::new(HAND_WIDTH as f32, HAND_HEIGHT as f32) * 0.5;
        (self.points[INDEX_TIP] - half) * (self.scene.palm / PALM)
    }

    fn put_middle(&self, picture: f32) -> Vec2 {
        let last = self.way.len().saturating_sub(1);
        let at = |i: usize| self.way.get(i.min(last)).copied().unwrap_or_default();
        let whole = picture.max(0.0) as usize;
        // The open shutter also sees a little of what comes next: goes on as before.
        let tip = if whole >= last && last > 0 {
            at(last) + (at(last) - at(last - 1)) * (picture - last as f32)
        } else {
            at(whole).lerp(at(whole + 1), picture.max(0.0).fract())
        };
        tip - self.tip_from_middle()
    }

    /// How far a shaking phone is off, in pixels.
    fn camera(&self, picture: f32) -> Vec2 {
        if !matches!(self.scene.extra, Extra::Shaking | Extra::Everything) {
            return Vec2::default();
        }
        let wave = |turns: f32, shift: f32| {
            (std::f32::consts::TAU * turns * picture / FPS as f32 + shift).sin()
        };
        Vec2::new(
            5.0 * wave(5.3, 0.0) + 3.0 * wave(8.9, 2.0),
            6.0 * wave(6.1, 1.0) + 3.0 * wave(9.7, 0.0),
        )
    }

    pub fn is_there(&self, picture: usize) -> bool {
        match self.scene.extra {
            Extra::Nobody => false,
            Extra::ComesAndGoes => (picture / 30).is_multiple_of(2),
            _ => true,
        }
    }

    fn place(&self, picture: f32) -> Place {
        let t = picture / FPS as f32;
        let wave = |turns: f32, shift: f32| (std::f32::consts::TAU * turns * t + shift).sin();
        let by = match self.scene.moves {
            Move::Still => Vec2::default(),
            Move::Wave(far, turns) => Vec2::new(
                far * wave(turns, 0.0) + far * 0.25 * wave(turns * 2.3, 0.0),
                far * 0.9 * wave(turns * 0.74, 1.0),
            ),
            Move::Free => Vec2::default(),
            Move::Icons => {
                const EACH: f32 = 26.0;
                let n = (picture.max(0.0) / EACH) as usize;
                let u = ((picture.max(0.0) % EACH) / 13.0).min(1.0);
                let ease = u * u * u * (u * (6.0 * u - 15.0) + 10.0);
                self.stops[n].lerp(self.stops[n + 1], ease)
            }
        };
        // No hand is quite still: slow sway and fast trembling.
        let sway = Vec2::new(1.2 * wave(0.33, 0.0), wave(0.27, 1.0));
        let shaking = Vec2::new(0.25 * wave(8.7, 0.0), 0.25 * wave(7.9, 0.0));
        let (angle, size) = match self.scene.extra {
            Extra::Turning => (0.6 * wave(0.45, 0.0), 1.0 + 0.35 * wave(0.3, 0.5)),
            Extra::Everything => (0.4 * wave(0.45, 0.0), 1.0 + 0.2 * wave(0.3, 0.5)),
            _ => (0.0, 1.0),
        };
        let middle = match (self.scene.moves, self.scene.extra) {
            (Move::Free, _) => self.put_middle(picture),
            (_, Extra::Edge) => Vec2::new(WIDTH as f32 * 0.88, HEIGHT as f32 * 0.5),
            _ => Vec2::new(WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5),
        };
        Place {
            middle: middle + by + sway + shaking + self.camera(picture),
            scale: self.scene.palm / PALM * size,
            angle,
        }
    }

    /// In pixels of the picture.
    pub fn truth(&self, picture: usize) -> [Vec2; COUNT] {
        let place = self.place(picture as f32);
        let (sin, cos) = place.angle.sin_cos();
        self.points.map(|p| {
            let p = p - Vec2::new(HAND_WIDTH as f32, HAND_HEIGHT as f32) * 0.5;
            let p = p * place.scale;
            place.middle + Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos)
        })
    }

    /// The index fingertip without the shaking of the phone: what the person means.
    pub fn steady_tip(&self, picture: usize) -> Vec2 {
        self.truth(picture)[INDEX_TIP] - self.camera(picture as f32)
    }

    /// Paints RGBA pixels without padding.
    pub fn paint(&mut self, picture: usize, to: &mut [u8]) {
        let extra = self.scene.extra;
        let shakes = matches!(extra, Extra::Shaking | Extra::Everything);
        for (to, from) in self.sharp.iter_mut().zip(&self.background) {
            *to = if shakes { 0 } else { u16::from(*from) * 3 };
        }
        // In front of a window the hand is a dark shape.
        let shade = if extra == Extra::Window { 0.3 } else { 1.0 };
        for shift in SHUTTER {
            let at = picture as f32 + shift;
            let behind = if shakes {
                shifted(&self.background, self.camera(at), &mut self.moved);
                for (to, from) in self.sharp.iter_mut().zip(&self.moved) {
                    *to += u16::from(*from);
                }
                &self.moved
            } else {
                &self.background
            };
            if extra == Extra::OtherHand {
                let place = Place {
                    middle: Vec2::new(105.0, 170.0),
                    scale: 62.0 / PALM,
                    angle: 0.2,
                };
                add_hand(&place, Shape::Fist, 0.9, behind, &mut self.sharp);
            }
            if self.is_there(picture) {
                let place = self.place(at);
                add_hand(&place, self.scene.shape, shade, behind, &mut self.sharp);
            }
        }
        if extra == Extra::Covered {
            let truth = self.truth(picture);
            let across = 110.0 * (picture as f32 / FPS as f32 * 2.2).sin();
            let middle = truth[INDEX_PIP] + Vec2::new(across, 0.0);
            cover(middle, Vec2::new(17.0, 90.0), &mut self.sharp);
        }
        let light = match extra {
            Extra::Flicker if picture / 2 % 2 == 1 => self.scene.light * 0.4,
            Extra::Lamp if picture / 20 % 2 == 1 => self.scene.light * 0.06,
            _ => self.scene.light,
        };
        if extra == Extra::Lamp {
            self.exposed_for *= (light / self.exposed_for).powf(0.3);
        } else {
            self.exposed_for = light;
        }
        self.set_light(light);
        for (to, from) in to
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(self.sharp.as_chunks::<3>().0)
        {
            let grain = self.random.next();
            for c in 0..3 {
                let step = (grain >> (c * 8)) as usize & 255;
                to[c] = self.grain[usize::from(from[c] / 3).min(255) * 256 + step];
            }
            to[3] = 255;
        }
    }

    /// A camera makes a dark picture brighter, and its grain with it.
    fn set_light(&mut self, light: f32) {
        // Changes with every picture while the camera follows the lamp.
        let key = light * 1000.0 + self.exposed_for;
        if key == self.grain_light {
            return;
        }
        self.grain_light = key;
        let gain = (1.0 / self.exposed_for).min(8.0);
        for v in 0..256 {
            let real = (v as f32 / 255.0).powf(2.2) * light;
            let spread = (real / 900.0 + 0.004 * 0.004).sqrt();
            for step in 0..256 {
                let seen = real + spread * normal((step as f32 + 0.5) / 256.0);
                self.grain[v * 256 + step] =
                    ((seen * gain).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
            }
        }
    }
}

/// The background, moved. What comes in at the sides repeats the edge.
fn shifted(from: &[u8], by: Vec2, to: &mut Vec<u8>) {
    to.resize(from.len(), 0);
    let source = |v: usize, by: f32, end: usize| {
        (v as i32 - by.round() as i32).clamp(0, end as i32 - 1) as usize
    };
    for y in 0..HEIGHT {
        let row = source(y, by.y, HEIGHT) * WIDTH;
        for x in 0..WIDTH {
            let (a, b) = ((y * WIDTH + x) * 3, (row + source(x, by.x, WIDTH)) * 3);
            to[a..a + 3].copy_from_slice(&from[b..b + 3]);
        }
    }
}

/// Something dark in front of everything.
fn cover(middle: Vec2, half: Vec2, sharp: &mut [u16]) {
    let range = |m: f32, half: f32, end: usize| {
        (m - half).clamp(0.0, end as f32) as usize..(m + half).clamp(0.0, end as f32) as usize
    };
    for y in range(middle.y, half.y, HEIGHT) {
        for x in range(middle.x, half.x, WIDTH) {
            let i = (y * WIDTH + x) * 3;
            sharp[i..i + 3].copy_from_slice(&[52 * 3, 58 * 3, 66 * 3]);
        }
    }
}

/// Adds what the hand changes at one moment.
fn add_hand(place: &Place, shape: Shape, shade: f32, background: &[u8], sharp: &mut [u16]) {
    let first = (PIXELS + COUNT * 8) * shape as usize;
    let hand = &HANDS[first..first + PIXELS];
    let (sin, cos) = place.angle.sin_cos();
    let half = Vec2::new(HAND_WIDTH as f32, HAND_HEIGHT as f32) * 0.5;
    let reach = half.length() * place.scale + 2.0;
    let range = |middle: f32, end: usize| {
        (middle - reach).max(0.0) as usize..((middle + reach).max(0.0) as usize).min(end)
    };
    for y in range(place.middle.y, HEIGHT) {
        for x in range(place.middle.x, WIDTH) {
            let d = (Vec2::new(x as f32, y as f32) - place.middle) * (1.0 / place.scale);
            let p = Vec2::new(d.x * cos + d.y * sin, d.y * cos - d.x * sin) + half;
            if p.x < 0.0
                || p.y < 0.0
                || p.x >= (HAND_WIDTH - 1) as f32
                || p.y >= (HAND_HEIGHT - 1) as f32
            {
                continue;
            }
            let (left, top) = (p.x as usize, p.y as usize);
            let (fx, fy) = (p.x - left as f32, p.y - top as f32);
            let at = (top * HAND_WIDTH + left) * 4;
            let mix = |c: usize| {
                let v = |i: usize| f32::from(hand[i + c]);
                let above = v(at) * (1.0 - fx) + v(at + 4) * fx;
                let below = v(at + HAND_WIDTH * 4) * (1.0 - fx) + v(at + HAND_WIDTH * 4 + 4) * fx;
                above * (1.0 - fy) + below * fy
            };
            let solid = mix(3) / 255.0;
            if solid <= 0.0 {
                continue;
            }
            let i = (y * WIDTH + x) * 3;
            for c in 0..3 {
                let before = f32::from(background[i + c]);
                let change = (mix(c) * shade - before) * solid;
                sharp[i + c] = (f32::from(sharp[i + c]) + change) as u16;
            }
        }
    }
}

/// How many deviations above the middle this part of a normal distribution ends (Acklam's middle
/// part and a simple tail are close enough here).
fn normal(p: f32) -> f32 {
    let t = (-2.0 * p.min(1.0 - p).ln()).sqrt();
    let v = t
        - (2.515_517 + t * (0.802_853 + t * 0.010_328))
            / (1.0 + t * (1.432_788 + t * (0.189_269 + t * 0.001_308)));
    if p < 0.5 { -v } else { v }
}

fn background(random: &mut Random, extra: Extra) -> Vec<u8> {
    let mut out = vec![0u8; WIDTH * HEIGHT * 3];
    let mut fill =
        |inside: &dyn Fn(f32, f32) -> bool, color: [f32; 3], texture: f32, r: &mut Random| {
            let wave = Vec2::new(r.between(0.02, 0.4), r.between(0.02, 0.4));
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let (fx, fy) = (x as f32, y as f32);
                    if inside(fx, fy) {
                        let v = texture * ((fx * wave.x).sin() * (fy * wave.y).cos());
                        let shade = 1.0 - 0.25 * fy / HEIGHT as f32;
                        for c in 0..3 {
                            out[(y * WIDTH + x) * 3 + c] =
                                ((color[c] + v) * shade).clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
        };
    fill(&|_, _| true, [150.0, 146.0, 138.0], 10.0, random);
    for _ in 0..26 {
        let (x, y) = (random.between(-40.0, 460.0), random.between(-40.0, 620.0));
        let (w, h) = (random.between(20.0, 190.0), random.between(20.0, 190.0));
        let color = std::array::from_fn(|_| random.between(20.0, 235.0));
        let texture = random.between(0.0, 35.0);
        fill(
            &|a, b| a > x && b > y && a < x + w && b < y + h,
            color,
            texture,
            random,
        );
    }
    if extra == Extra::Window {
        fill(
            &|a, b| (30.0..450.0).contains(&a) && (20.0..470.0).contains(&b),
            [252.0, 253.0, 255.0],
            4.0,
            random,
        );
    }
    if matches!(extra, Extra::Skin | Extra::Nobody | Extra::Everything) {
        // Round and long, like faces and arms.
        for (x, y, w, h) in [
            (150.0, 190.0, 85.0, 110.0),
            (330.0, 420.0, 60.0, 190.0),
            (90.0, 520.0, 150.0, 45.0),
        ] {
            let color = [198.0, 150.0, 126.0];
            fill(
                &|a, b| ((a - x) / w).powi(2) + ((b - y) / h).powi(2) < 1.0,
                color,
                14.0,
                random,
            );
        }
    }
    out
}
