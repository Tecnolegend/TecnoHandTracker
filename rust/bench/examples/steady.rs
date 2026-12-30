//! `steady libLiteRt.so models.task points.tflite|- ms grain pictures.rgba...`: real photos of a pointing hand (480x640, RGBA)
//! as a camera would film them for ten seconds: the hand sways and trembles in front of a background that stands still, the
//! light flickers, the picture has grain. How much does the cursor move? With `TRACE=1` prints every picture. A file with
//! many photos gets one line for each. `PICTURES=120` films for four seconds, `SWAY=2.5` sways as much as filmed hands.
use std::f32::consts::TAU;
use tht_analyzer::{Analyzer, Runtime, package};
use tht_bench::scene::{HEIGHT, WIDTH};
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{COUNT, INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Engine, Event, Hand, Rotation, Settings, Vec2};

const FPS: f32 = 30.0;

static SWAY: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

/// An arm in the air: slow sway of about two pixels and a trembling of half a pixel.
fn hand_at(t: f32) -> Vec2 {
    let wave = |turns: f32, shift: f32| (TAU * turns * t + shift).sin();
    let much = *SWAY.get_or_init(|| std::env::var("SWAY").map_or(1.0, |v| v.parse().unwrap()));
    Vec2::new(
        1.6 * wave(0.31, 0.0) + 0.9 * wave(0.83, 2.0) + 0.5 * wave(2.1, 1.0) + 0.5 * wave(7.7, 0.5),
        1.5 * wave(0.23, 1.0) + 0.9 * wave(0.71, 0.3) + 0.5 * wave(1.9, 2.0) + 0.5 * wave(8.3, 0.0),
    ) * much
}

struct Camera {
    photo: Vec<u8>,
    /// How much of the movement each pixel takes part in.
    moves: Vec<f32>,
    seed: u32,
}

impl Camera {
    fn new(photo: &[u8], hand: &[Vec2; COUNT]) -> Self {
        let bones = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (0, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (0, 9),
            (9, 10),
            (10, 11),
            (11, 12),
            (0, 13),
            (13, 14),
            (14, 15),
            (15, 16),
            (0, 17),
            (17, 18),
            (18, 19),
            (19, 20),
            (5, 17),
            (1, 17),
        ];
        let palm = hand[WRIST].distance(hand[MIDDLE_MCP]);
        let moves = (0..WIDTH * HEIGHT)
            .map(|i| {
                let p = Vec2::new((i % WIDTH) as f32, (i / WIDTH) as f32);
                let away = bones
                    .iter()
                    .map(|&(a, b)| {
                        let (a, d) = (hand[a], hand[b] - hand[a]);
                        let v = p - a;
                        let along = (v.x * d.x + v.y * d.y) / (d.x * d.x + d.y * d.y).max(1e-6);
                        p.distance(a + d * along.clamp(0.0, 1.0))
                    })
                    .fold(f32::INFINITY, f32::min);
                (1.0 - (away / palm - 0.16) / 0.12).clamp(0.0, 1.0)
            })
            .collect();
        Self {
            photo: photo.to_vec(),
            moves,
            seed: 9,
        }
    }

    fn take(&mut self, by: Vec2, light: f32, grain: f32, to: &mut [u8]) {
        for (i, to) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let part = self.moves[i];
            let x = ((i % WIDTH) as f32 - by.x * part).clamp(0.0, WIDTH as f32 - 1.01);
            let y = ((i / WIDTH) as f32 - by.y * part).clamp(0.0, HEIGHT as f32 - 1.01);
            let (u, v) = (x.fract(), y.fract());
            let at = (y as usize * WIDTH + x as usize) * 4;
            for c in 0..3 {
                let p = |o: usize| f32::from(self.photo[at + o + c]);
                let value = (p(0) * (1.0 - u) + p(4) * u) * (1.0 - v)
                    + (p(WIDTH * 4) * (1.0 - u) + p(WIDTH * 4 + 4) * u) * v;
                let mut noise = 0.0;
                for _ in 0..3 {
                    self.seed ^= self.seed << 13;
                    self.seed ^= self.seed >> 17;
                    self.seed ^= self.seed << 5;
                    noise += (self.seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
                }
                to[c] = (value * light + noise * grain) as u8;
            }
            to[3] = 255;
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trace = std::env::var_os("TRACE").is_some();
    let runtime = Runtime::open(&args[0]).unwrap();
    let models = std::fs::read(&args[1]).unwrap();
    let finder = package::file(&models, "hand_detector.tflite").unwrap();
    let points = match args[2].as_str() {
        "-" => package::file(&models, "hand_landmarks_detector.tflite")
            .unwrap()
            .to_vec(),
        path => std::fs::read(path).unwrap(),
    };
    let takes = args[3].parse::<f64>().unwrap() / 1000.0;
    let grain: f32 = args[4].parse().unwrap();
    let mut analyzer = Analyzer::new(&runtime, finder, &points, 1).unwrap();
    let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let upright = |p: Vec2| Rotation::Deg0.upright(Vec2::new(p.x / size.x, p.y / size.y), true);
    let screen = Vec2::new(720.0, 1600.0);
    let settings = Settings::default();
    let on_screen = |tip: Vec2| {
        let p = settings
            .active_area()
            .map(upright(tip), settings.sensitivity);
        Vec2::new(p.x * screen.x, p.y * screen.y)
    };
    let pictures = std::env::var("PICTURES").map_or(300, |v| v.parse().unwrap());
    let photos = args[5..].iter().flat_map(|path| {
        let all = std::fs::read(path).unwrap();
        let name = path.rsplit('/').next().unwrap().to_string();
        let each = all
            .as_chunks::<{ WIDTH * HEIGHT * 4 }>()
            .0
            .iter()
            .map(|p| p.to_vec());
        let each: Vec<_> = each.enumerate().collect();
        each.into_iter()
            .map(move |(n, photo)| (format!("{name}#{n}"), photo))
    });
    for (name, photo) in photos {
        analyzer.forget();
        let mut first = None;
        for i in 0..4 {
            let picture = Picture::new(&photo, WIDTH, HEIGHT, WIDTH * 4).unwrap();
            first = analyzer.find(picture, 0, f64::from(i) / 30.0).unwrap();
        }
        let Some(first) = first else {
            println!("{name} no hand");
            continue;
        };
        analyzer.forget();
        let rest = first.points.map(|p| Vec2::new(p.x * size.x, p.y * size.y));
        let mut camera = Camera::new(&photo, &rest);
        let mut bytes = vec![0; photo.len()];
        let mut engine = Engine::new(settings.clone(), screen.x, screen.y);
        let mut follower = Follower::default();
        let mut pending: Option<(Option<tht_analyzer::Found>, f64)> = None;
        let (mut path_shown, mut truth, mut seen, mut followed) = (vec![], vec![], vec![], vec![]);
        let (mut frozen, mut hidden, mut events, mut lost) = (0, 0, String::new(), 0);
        let (mut awake, mut touched, mut gripped) = (false, 0, 0);
        let mut before = 0.0;
        let mut last = None;
        for i in 0..pictures {
            let t = i as f32 / FPS;
            let time = 1.0 + f64::from(t);
            let by = hand_at(t);
            // Lamps flicker with the mains, and the camera keeps adjusting its brightness.
            let light = 1.0 + 0.03 * (TAU * 0.9 * t).sin() + 0.02 * (TAU * 9.7 * t).sin();
            camera.take(by, light, grain, &mut bytes);
            let mut moved = false;
            if let Some((found, taken)) = pending.take_if(|p| p.1 + takes <= time) {
                lost += usize::from(found.is_none());
                let hand = found.as_ref().map(|f| {
                    Hand::from_camera(&f.points, size.x, size.y, Rotation::Deg0, true)
                        .with_space(&f.world)
                });
                let tip = found.and_then(|f| {
                    let pixel =
                        |i: usize| Vec2::new(f.points[i].x * size.x, f.points[i].y * size.y);
                    let then = hand_at((taken - 1.0) as f32);
                    seen.push(pixel(INDEX_TIP) - then);
                    let palm = pixel(WRIST).distance(pixel(MIDDLE_MCP));
                    let tip = follower.correct(pixel(INDEX_TIP), palm, taken)?;
                    Some((upright(tip), before))
                });
                let out = engine.process_late(hand.as_ref(), taken, tip);
                if !matches!(out.event, Event::None) {
                    touched += 1;
                    events += &format!(" {:?}@{t:.1}", out.event);
                }
                moved |= last.is_none_or(|l: tht_core::Output| l.cursor != out.cursor);
                last = Some(out);
            }
            let picture = Picture::new(&bytes, WIDTH, HEIGHT, WIDTH * 4).unwrap();
            if let Some(tip) = follower.picture(picture, time) {
                followed.push(tip - by);
                if let Some(out) = engine.follow(upright(tip), time) {
                    moved |= last.is_none_or(|l| l.cursor != out.cursor);
                    last = Some(out);
                }
            }
            if pending.is_none() {
                pending = Some((analyzer.find(picture, 0, time).unwrap(), time));
            }
            before = time;
            let Some(out) = last else { continue };
            if i < 45 {
                continue;
            }
            awake |= out.visible;
            gripped += usize::from(out.grip.is_some());
            frozen += usize::from(!moved);
            hidden += usize::from(!out.visible);
            let c = Vec2::new(out.cursor.x * screen.x, out.cursor.y * screen.y);
            if trace {
                let m = on_screen(rest[INDEX_TIP] + by);
                println!(
                    "{i} {:.1} {:.1} true {:.1} {:.1} {}",
                    c.x,
                    c.y,
                    m.x,
                    m.y,
                    if moved { "" } else { "rests" }
                );
            }
            path_shown.push(c);
            truth.push(on_screen(rest[INDEX_TIP] + by));
        }
        // How far it moves between two pictures, how much of that is back and forth, and the whole range.
        let report = |p: &[Vec2]| {
            let mut steps: Vec<f32> = p.windows(2).map(|p| p[0].distance(p[1])).collect();
            let mut shakes: Vec<f32> = p
                .windows(3)
                .map(|p| p[1].distance(p[0].lerp(p[2], 0.5)))
                .collect();
            steps.sort_by(f32::total_cmp);
            shakes.sort_by(f32::total_cmp);
            let range = |f: fn(&Vec2) -> f32| {
                p.iter().map(f).fold(f32::MIN, f32::max) - p.iter().map(f).fold(f32::MAX, f32::min)
            };
            format!(
                "way {:4.0}/s, shake {:4.2} p95 {:5.2} max {:5.1}, range {:3.0}x{:3.0}",
                steps.iter().sum::<f32>() / p.len() as f32 * FPS,
                shakes[shakes.len() / 2],
                shakes[shakes.len() * 95 / 100],
                shakes[shakes.len() - 1],
                range(|p| p.x),
                range(|p| p.y)
            )
        };
        let spread = |p: &[Vec2]| {
            let n = p.len().max(1) as f32;
            let mean = p.iter().fold(Vec2::default(), |a, b| a + *b) * (1.0 / n);
            (p.iter().map(|p| p.distance(mean).powi(2)).sum::<f32>() / n).sqrt()
        };
        let kind = if !awake {
            "never pointed"
        } else if touched > 0 {
            "touches by mistake"
        } else if gripped > 5 {
            "stuck in a grip"
        } else if frozen > path_shown.len() / 2 {
            "stands still"
        } else {
            "fine"
        };
        println!("{name} [{}] cursor {}", kind, report(&path_shown));
        println!(
            "  finger {} | tip error px: detector {:.2}, followed {:.2} | rests {frozen}, hidden {hidden}, lost {lost},{events}",
            report(&truth),
            spread(&seen),
            spread(&followed[20.min(followed.len())..]),
        );
    }
}
