//! `strokes points.bin times.txt from to`: plays recorded points of a hand (written by `replay`) faster and slower and
//! at other moments, 30 pictures per second, and counts what the engine makes of the pictures `from` to `to`.
use tht_core::landmark::COUNT;
use tht_core::{Engine, Event, Hand, Rotation, Settings, Vec2};

const ROW: usize = 1 + COUNT * 5;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&args[0]).unwrap();
    let all: Vec<f32> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let times: Vec<f64> = std::fs::read_to_string(&args[1])
        .unwrap()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    let (from, to): (f32, f32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let rows: Vec<&[f32; ROW]> = all
        .as_chunks::<ROW>()
        .0
        .iter()
        .filter(|r| (from..to).contains(&r[0]))
        .collect();
    let time = |r: &[f32; ROW]| times[r[0] as usize];
    let start = time(rows[0]);
    let long = time(rows[rows.len() - 1]) - start;
    for speed in [0.6, 1.0, 1.4, 1.8] {
        let (mut down, mut up, mut other) = (vec![], vec![], 0);
        for phase in 0..12 {
            let mut engine = Engine::new(Settings::default(), 720.0, 1600.0);
            let (mut d, mut u) = (0, 0);
            for n in 0.. {
                let t = f64::from(n) / 30.0;
                let at = start + (t + f64::from(phase) / 360.0) * speed;
                if at - start >= long {
                    break;
                }
                let next = rows.iter().position(|r| time(r) > at).unwrap().max(1);
                let (a, b) = (rows[next - 1], rows[next]);
                let k = ((at - time(a)) / (time(b) - time(a))) as f32;
                let v = |i: usize| a[1 + i] + (b[1 + i] - a[1 + i]) * k;
                let points: [Vec2; COUNT] =
                    std::array::from_fn(|i| Vec2::new(v(i * 2), v(i * 2 + 1)));
                let space: [[f32; 3]; COUNT] =
                    std::array::from_fn(|i| std::array::from_fn(|c| v(COUNT * 2 + i * 3 + c)));
                let hand = Hand::from_camera(&points, 480.0, 640.0, Rotation::Deg0, true)
                    .with_space(&space);
                let out = engine.process(Some(&hand), 1.0 + t);
                match out.event {
                    Event::Up if out.fling.y < 0.0 => d += 1,
                    Event::Up if out.fling.y > 0.0 => u += 1,
                    Event::Tap | Event::Trigger(_) | Event::Cancel | Event::Up => other += 1,
                    _ => {}
                }
            }
            down.push(d);
            up.push(u);
        }
        println!("{speed} x: scrolls down {down:?} up {up:?}, other {other}");
    }
}
