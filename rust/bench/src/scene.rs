//! Draws the camera pictures of the benchmark: a photographed hand in front of a cluttered
//! background, with motion blur and the grain of poor light. The true place of every point of the
//! hand is known. The same scene always gives the same pictures.

use tht_core::Vec2;
use tht_core::landmark::COUNT;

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

pub const SCENES: [Scene; 17] = [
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
];

struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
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
            points: std::array::from_fn(|i| {
                let at = (PIXELS + COUNT * 8) * scene.shape as usize + PIXELS + i * 8;
                let read = |at: usize| {
                    f32::from_le_bytes([HANDS[at], HANDS[at + 1], HANDS[at + 2], HANDS[at + 3]])
                };
                Vec2::new(read(at), read(at + 4))
            }),
        }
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
        let (angle, size) = if self.scene.extra == Extra::Turning {
            (0.6 * wave(0.45, 0.0), 1.0 + 0.35 * wave(0.3, 0.5))
        } else {
            (0.0, 1.0)
        };
        Place {
            middle: Vec2::new(WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5) + by + sway + shaking,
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

    /// Paints RGBA pixels without padding.
    pub fn paint(&mut self, picture: usize, to: &mut [u8]) {
        for (to, from) in self.sharp.iter_mut().zip(&self.background) {
            *to = u16::from(*from) * 3;
        }
        if self.is_there(picture) {
            for shift in SHUTTER {
                let place = self.place(picture as f32 + shift);
                add_hand(&place, self.scene.shape, &self.background, &mut self.sharp);
            }
        }
        let light = match self.scene.extra {
            Extra::Flicker if picture / 2 % 2 == 1 => self.scene.light * 0.4,
            _ => self.scene.light,
        };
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
        if light == self.grain_light {
            return;
        }
        self.grain_light = light;
        let gain = (1.0 / light).min(8.0);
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

/// Adds what the hand changes at one moment.
fn add_hand(place: &Place, shape: Shape, background: &[u8], sharp: &mut [u16]) {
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
                let change = (mix(c) - before) * solid;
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
    if matches!(extra, Extra::Skin | Extra::Nobody) {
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
