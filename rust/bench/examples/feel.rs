//! `feel [points.bin times.txt]`: how the cursor feels, without pictures, in seconds. A drawn hand points while it sways
//! and trembles as filmed hands do, crosses the screen, and aims at icons with somebody's eyes on the late cursor.
//! With points written by `replay` the hand also rests exactly as in the calmest moments of that film.
use std::f32::consts::TAU;
use tht_bench::person::Person;

use tht_core::landmark::{COUNT, INDEX_TIP};
use tht_core::pose::{Shape, points};
use tht_core::{Engine, Event, Hand, Rotation, Settings, Target, Vec2};

const SCREEN: Vec2 = Vec2::new(720.0, 1600.0);
const FPS: f64 = 30.0;
/// Camera, analysis and screen, in pictures.
const LATE: usize = 2;
const SEEDS: u32 = 6;
const ROW: usize = 1 + COUNT * 5;

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        for _ in 0..3 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            sum += (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0;
        }
        sum
    }
}

/// How far a hand held still is from its place, in pixels of the screen. Filmed: 20 to 45 within a second,
/// and 1 to 3 more from picture to picture because the points are not exact.
fn sway(t: f32, seed: f32, noise: &mut Noise) -> Vec2 {
    let wave = |turns: f32, n: f32| (TAU * (turns * t + seed * n)).sin();
    Vec2::new(
        9.0 * wave(0.31, 0.37)
            + 5.0 * wave(0.83, 0.71)
            + 2.5 * wave(2.1, 0.13)
            + noise.next() * 1.3,
        13.0 * wave(0.23, 0.53)
            + 8.0 * wave(0.71, 0.29)
            + 4.0 * wave(1.9, 0.91)
            + noise.next() * 2.3,
    )
}

struct Hands {
    engine: Engine,
    shape: [Vec2; COUNT],
    now: usize,
}

impl Hands {
    fn new(settings: Settings, targets: &[Target]) -> Self {
        let mut engine = Engine::new(settings, SCREEN.x, SCREEN.y);
        engine.set_targets(targets.iter().copied());
        let shape = points(Shape::Point);
        Self {
            engine,
            shape,
            now: 0,
        }
    }

    /// The hand points at `at`, in pixels of the screen.
    fn point(&mut self, at: Vec2) -> tht_core::Output {
        let area = Settings::default().active_area();
        let x = area.left + at.x / SCREEN.x * (area.right - area.left);
        let y = area.top + at.y / SCREEN.y * (area.bottom - area.top);
        let palm = 0.16;
        let raw = self
            .shape
            .map(|p| Vec2::new(x * 0.75, y) + (p - self.shape[INDEX_TIP]) * palm)
            .map(|p| Vec2::new(p.x / 0.75, p.y));
        let hand = Hand::from_camera(&raw, 480.0, 640.0, Rotation::Deg0, false);
        self.now += 1;
        self.engine.process(Some(&hand), self.now as f64 / FPS)
    }
}

fn on_screen(c: Vec2) -> Vec2 {
    Vec2::new(c.x * SCREEN.x, c.y * SCREEN.y)
}

fn middle(mut v: Vec<f32>, q: f32) -> f32 {
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * q) as usize]
}

/// Way per second and largest range within a second, up to down and side to side.
fn unrest(path: &[Vec2], fps: usize) -> (f32, f32) {
    let way: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let ranges = path
        .windows(fps)
        .map(|w| {
            let span = |f: fn(&Vec2) -> f32| {
                let (lo, hi) = w
                    .iter()
                    .map(f)
                    .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
                hi - lo
            };
            span(|p| p.x).max(span(|p| p.y))
        })
        .collect();
    (way / path.len() as f32 * fps as f32, middle(ranges, 0.5))
}

type Page = fn() -> Vec<Target>;
/// What auto aim meets: a home screen, a bar of small buttons under rows that can be tapped, keys side by side.
const PAGES: [(&str, Page, f32); 3] = [
    (
        "home screen",
        || grid((4, 7), (0.125, 0.11), (0.25, 0.13), Vec2::new(55.0, 55.0)),
        40.0,
    ),
    (
        "small buttons",
        || {
            let rows = grid((1, 7), (0.5, 0.2), (1.0, 0.085), Vec2::new(350.0, 64.0));
            let ends = grid((2, 7), (0.78, 0.2), (0.12, 0.085), Vec2::new(28.0, 28.0));
            let bar = grid((6, 1), (0.1, 0.92), (0.16, 1.0), Vec2::new(30.0, 30.0));
            [ends, bar, rows].concat()
        },
        24.0,
    ),
    (
        "keys",
        || grid((7, 8), (0.08, 0.25), (0.14, 0.065), Vec2::new(46.0, 48.0)),
        24.0,
    ),
];

fn grid(count: (usize, usize), first: (f32, f32), step: (f32, f32), half: Vec2) -> Vec<Target> {
    let half = Vec2::new(half.x / SCREEN.x, half.y / SCREEN.y);
    let place = |n: usize| {
        let (x, y) = ((n % count.0) as f32, (n / count.0) as f32);
        Vec2::new(first.0 + step.0 * x, first.1 + step.1 * y)
    };
    let all = (0..count.0 * count.1).map(place);
    all.map(|at| Target {
        min: at - half,
        max: at + half,
    })
    .collect()
}

/// Bits per second, targets reached and missed, wrong events, and how often the target changed for each one reached.
fn aims(settings: &Settings, radius: f32, page: Option<Page>, shaking: f32) -> [f32; 6] {
    let mut jumps = vec![];
    let (mut bits, mut seconds, mut reached, mut missed, mut wrong, mut changes) =
        (0.0, 0.0, 0, 0, 0, 0);
    for seed in 1..=SEEDS {
        let mut person = Person::new(seed, SCREEN, radius);
        let targets = page.map_or(vec![], |page| page());
        let mut settings = settings.clone();
        if !targets.is_empty() {
            // Rows are too large to need help.
            let small = targets.iter().filter(|t| t.max.x - t.min.x < 0.5);
            let middles = small.map(|t| on_screen((t.min + t.max) * 0.5));
            person.only_at(&middles.collect::<Vec<_>>());
            settings.auto_aim = std::env::var_os("NOAIM").is_none();
        }
        let mut hands = Hands::new(settings, &targets);
        let mut noise = Noise(seed * 7919);
        let mut seen = std::collections::VecDeque::from(vec![None; LATE]);
        let mut last = None;
        let mut way = [Vec2::default(); 3];
        for n in 0..1800 {
            let at = person.step(seen.pop_front().unwrap());
            let off = sway(n as f32 / 30.0, seed as f32, &mut noise) * shaking;
            let out = hands.point(at + off);
            wrong += u32::from(!matches!(out.event, Event::None));
            changes += u32::from(out.target != last);
            last = out.target;
            way = [way[1], way[2], on_screen(out.cursor)];
            if n > 30 {
                jumps.push((way[2] - way[1]).distance(way[1] - way[0]));
            }
            seen.push_back(out.visible.then_some(on_screen(out.cursor)));
        }
        let task = person.finish(1.0);
        bits += task.bits;
        seconds += task.seconds;
        reached += task.reached;
        missed += task.missed;
    }
    [
        bits / seconds,
        reached as f32,
        missed as f32,
        wrong as f32,
        changes as f32 / reached.max(1) as f32,
        middle(jumps, 0.95),
    ]
}

/// A hand that rests in worse conditions: swaying more, with points that shake as in dim light, or that are wrong for a
/// picture now and then. `aim` puts icons under it, also between two of them.
fn rests(
    settings: &Settings,
    name: &str,
    swaying: f32,
    shaking: f32,
    wrong: bool,
    aim: Option<Page>,
) {
    let (mut way, mut range, mut worst, mut step) = (vec![], vec![], vec![], vec![]);
    for seed in 1..=20 {
        let settings = Settings {
            auto_aim: aim.is_some(),
            ..settings.clone()
        };
        let mut hands = Hands::new(settings, &aim.map_or(vec![], |page| page()));
        let mut noise = Noise(seed * 104_729);
        let place = Vec2::new(200.0 + 16.0 * seed as f32, 500.0 + 30.0 * seed as f32);
        let mut path = vec![];
        for n in 0..360 {
            let mut at = place + sway(n as f32 / 30.0, seed as f32, &mut Noise(1)) * swaying;
            at = at + Vec2::new(noise.next() * 1.3, noise.next() * 2.3) * shaking;
            if wrong && n % 41 == 40 {
                at = at + Vec2::new(noise.next(), noise.next()) * 50.0;
            }
            let out = hands.point(at);
            if n >= 45 {
                path.push(on_screen(out.cursor));
            }
        }
        let (w, r) = unrest(&path, 30);
        way.push(w);
        range.push(r);
        let ranges = path.windows(30).map(|w| unrest(w, 30).1).collect();
        worst.push(middle(ranges, 1.0));
        step.push(middle(
            path.windows(2).map(|w| w[0].distance(w[1])).collect(),
            0.99,
        ));
    }
    println!(
        "rest, {name:14} {:4.1} px a second, worst second {:4.1}, way {:3.0} px/s, steps up to {:.1}",
        middle(range, 0.5),
        middle(worst, 0.8),
        middle(way, 0.5),
        middle(step, 0.5)
    );
}

/// How much the cursor wobbles while the hand moves straight on, and how far it is off on a circle.
fn moves(settings: &Settings, shaking: f32) {
    for speed in [100.0_f32, 300.0, 800.0] {
        let (mut wobble, mut off) = (vec![], vec![]);
        for seed in 1..=12 {
            let angle = seed as f32 * TAU / 12.0;
            let dir = Vec2::new(angle.cos(), angle.sin());
            let across = Vec2::new(-dir.y, dir.x);
            for circle in [false, true] {
                let mut hands = Hands::new(settings.clone(), &[]);
                let mut noise = Noise(seed * 977);
                let radius = 150.0;
                let mut path: Vec<(Vec2, Vec2)> = vec![];
                for n in 0..75 {
                    let far = (n as f32 / 30.0 - 1.0).max(0.0) * speed;
                    let turn = far / radius;
                    let at = if circle {
                        SCREEN * 0.5 + (dir * turn.cos() + across * turn.sin()) * radius
                    } else {
                        SCREEN * 0.5 + dir * (far - speed * 0.4).clamp(-300.0, 300.0)
                    };
                    let off = Vec2::new(noise.next() * 1.3, noise.next() * 2.3) * shaking;
                    path.push((at, on_screen(hands.point(at + off).cursor)));
                }
                let long = if circle {
                    75
                } else {
                    30 + (600.0 / speed * 30.0).min(24.0) as usize
                };
                let path = &path[36..long];
                if circle {
                    off.extend(path.iter().map(|p| p.0.distance(p.1)));
                } else {
                    let side = |p: &Vec2| p.x * across.x + p.y * across.y;
                    let bends = path.windows(3);
                    wobble.extend(
                        bends.map(|w| (side(&w[0].1) - 2.0 * side(&w[1].1) + side(&w[2].1)).abs()),
                    );
                }
            }
        }
        println!(
            "moves {speed:3} px/s, noise x{shaking}: wobbles {:.1} px, often {:.1}, on a circle {:.0} px off",
            middle(wobble.clone(), 0.5),
            middle(wobble, 0.95),
            middle(off, 0.5)
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let settings = Settings {
        smoothing: std::env::var("SMOOTH").map_or(0.5, |v| v.parse().unwrap()),
        ..Settings::default()
    };

    let (mut raw, mut way, mut range) = (vec![], vec![], vec![]);
    for seed in 1..=20 {
        let mut hands = Hands::new(settings.clone(), &[]);
        let mut noise = Noise(seed * 104_729);
        let place = Vec2::new(200.0 + 16.0 * seed as f32, 500.0 + 30.0 * seed as f32);
        let (mut input, mut path) = (vec![], vec![]);
        for n in 0..360 {
            let at = place + sway(n as f32 / 30.0, seed as f32, &mut noise);
            let out = hands.point(at);
            if n >= 45 {
                input.push(at);
                path.push(on_screen(out.cursor));
            }
        }
        raw.push(unrest(&input, 30).1);
        let (w, r) = unrest(&path, 30);
        way.push(w);
        range.push(r);
    }
    println!(
        "rest: hand {:.0} px a second, cursor {:.1} px, worst {:.1}, way {:.0} px/s",
        middle(raw, 0.5),
        middle(range.clone(), 0.5),
        middle(range, 1.0),
        middle(way, 0.5)
    );

    rests(&settings, "as filmed", 1.0, 1.0, false, None);
    rests(&settings, "sways twice", 2.0, 1.0, false, None);
    rests(&settings, "dim light", 1.0, 3.0, false, None);
    rests(&settings, "dark", 1.0, 5.0, false, None);
    rests(&settings, "wrong points", 1.0, 1.0, true, None);
    rests(&settings, "aim, icons", 1.0, 1.0, false, Some(PAGES[0].1));
    rests(&settings, "aim, keys", 1.0, 1.0, false, Some(PAGES[2].1));
    rests(
        &settings,
        "aim, keys, dim",
        1.5,
        3.0,
        false,
        Some(PAGES[2].1),
    );
    moves(&settings, 1.0);
    moves(&settings, 3.0);
    if std::env::var_os("REST").is_some() {
        return;
    }
    if let [points, times] = &args[..] {
        film(&settings, points, times);
    }

    // Reaches of several lengths: how late the cursor is, and how far it shoots past.
    for (far, seconds) in [(60.0_f32, 0.5), (150.0, 0.5), (400.0, 0.6), (900.0, 0.8)] {
        let (mut late, mut past, mut ends) = (vec![], vec![], vec![]);
        for seed in 1..=12 {
            let mut hands = Hands::new(settings.clone(), &[]);
            let mut noise = Noise(seed * 31);
            let angle = seed as f32 * TAU / 12.0;
            let way = Vec2::new(angle.cos() * far.min(500.0), angle.sin() * far);
            let from = SCREEN * 0.5 - way * 0.5;
            let mut log = vec![];
            for n in 0..90 {
                let u = ((n as f32 / 30.0 - 1.0) / seconds).clamp(0.0, 1.0);
                let ease = u * u * u * (u * (6.0 * u - 15.0) + 10.0);
                let at = from + way * ease;
                let off = Vec2::new(noise.next() * 1.3, noise.next() * 2.3);
                let c = on_screen(hands.point(at + off).cursor);
                log.push((at, c));
            }
            let dir = way * (1.0 / way.length());
            let along = |p: Vec2| (p.x - from.x) * dir.x + (p.y - from.y) * dir.y;
            let half = way.length() * 0.5;
            let when = |f: &dyn Fn(usize) -> f32| {
                let n = (30..90).find(|&n| f(n) >= half).unwrap_or(89);
                n as f32 - (f(n) - half) / (f(n) - f(n - 1)).max(1e-3)
            };
            late.push((when(&|n| along(log[n].1)) - when(&|n| along(log[n].0))) * 1000.0 / 30.0);
            past.push(log[30..].iter().map(|l| along(l.1)).fold(0.0, f32::max) - way.length());
            ends.push(log[89].1.distance(log[89].0));
        }
        println!(
            "way {far:4}: {:3.0} ms late, {:3.0} px past, ends {:.0} px off",
            middle(late, 0.5),
            middle(past, 0.5),
            middle(ends, 0.5)
        );
    }

    let show = |name: &str, [speed, reached, missed, wrong, changes, jumps]: [f32; 6]| {
        println!(
            "{name:22} {speed:.2} bit/s, {reached} reached, {missed} missed, {wrong} wrong, target changed {changes:.1} x each, jumps {jumps:.0} px"
        );
    };
    if std::env::var_os("AIM").is_none() {
        show("icons, still", aims(&settings, 55.0, None, 0.0));
        show("icons, sway", aims(&settings, 55.0, None, 1.0));
        show("small, sway", aims(&settings, 28.0, None, 1.0));
    }
    for (name, page, radius) in PAGES {
        show(
            &format!("aim: {name}"),
            aims(&settings, radius, Some(page), 1.0),
        );
    }
}

/// The calmest moments of a film, back and forth for some seconds.
fn film(settings: &Settings, points: &str, times: &str) {
    let raw = std::fs::read(points).unwrap();
    let all: Vec<f32> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let times: Vec<f64> = std::fs::read_to_string(times)
        .unwrap()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    let tip = |r: &[f32; ROW]| {
        let i = 1 + INDEX_TIP * 2;
        Vec2::new(r[i] / 0.5 * SCREEN.x, r[i + 1] / 0.45 * SCREEN.y)
    };
    let rows = all.as_chunks::<ROW>().0;
    let film: Vec<(f64, Vec2)> = rows
        .iter()
        .map(|r| (times[r[0] as usize], tip(r)))
        .collect();
    let mut windows = vec![];
    for i in 0..film.len() {
        let w: Vec<_> = film[i..]
            .iter()
            .take_while(|p| p.0 < film[i].0 + 1.5)
            .copied()
            .collect();
        if w.len() < 25 {
            continue;
        }
        let path: Vec<Vec2> = w.iter().map(|p| p.1).collect();
        windows.push((unrest(&path, path.len()).1, i, w));
    }
    windows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used: Vec<usize> = vec![];
    let (mut hand, mut way, mut range) = (vec![], vec![], vec![]);
    for (r, i, w) in windows {
        if r > 60.0 || used.len() >= 12 {
            break;
        }
        if used.iter().any(|u| u.abs_diff(i) < 30) {
            continue;
        }
        used.push(i);
        let long = w[w.len() - 1].0 - w[0].0;
        let mut hands = Hands::new(settings.clone(), &[]);
        let mut path = vec![];
        for n in 0..300 {
            let t = (n as f64 / FPS) % (2.0 * long);
            let t = w[0].0 + if t > long { 2.0 * long - t } else { t };
            let k = w
                .iter()
                .position(|p| p.0 >= t)
                .unwrap_or(w.len() - 1)
                .max(1);
            let (a, b) = (w[k - 1], w[k]);
            let share = ((t - a.0) / (b.0 - a.0)) as f32;
            let at = SCREEN * 0.5 + (a.1.lerp(b.1, share.clamp(0.0, 1.0)) - w[0].1);
            let out = hands.point(at);
            if n >= 45 {
                path.push(on_screen(out.cursor));
            }
        }
        let (ways, ranges) = unrest(&path, 30);
        hand.push(r);
        way.push(ways);
        range.push(ranges);
    }
    println!(
        "film: {} moments, hand {:.0} px, cursor {:.1} px a second, worst {:.1}, way {:.0} px/s",
        used.len(),
        middle(hand, 0.5),
        middle(range.clone(), 0.5),
        middle(range, 1.0),
        middle(way, 0.5)
    );
}
