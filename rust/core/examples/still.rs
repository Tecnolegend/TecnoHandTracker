//! How much the cursor shakes while the hand is still: `still pictures.rgba landmarks.txt`, in
//! pixels of a 720x1600 screen. The text has x and y of all landmarks, 0 to 1, for every picture.
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Engine, Hand, Rotation, Settings, Vec2};

const FPS: f64 = 30.0;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[2]).unwrap();
    let mut lines = text.lines();
    let size: Vec<usize> = lines
        .next()
        .unwrap()
        .split(' ')
        .map(|v| v.parse().unwrap())
        .collect();
    let (w, h) = (size[0], size[1]);
    let size = Vec2::new(w as f32, h as f32);
    let hands: Vec<[Vec2; 21]> = lines
        .map(|l| {
            let v: Vec<f32> = l.split(' ').map(|v| v.parse().unwrap()).collect();
            std::array::from_fn(|i| Vec2::new(v[i * 2], v[i * 2 + 1]))
        })
        .collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let pictures: Vec<&[u8]> = bytes.chunks_exact(w * h * 4).collect();
    let pixel = |p: Vec2| Vec2::new(p.x * size.x, p.y * size.y);
    let upright = |p: Vec2| Vec2::new(1.0 - p.x / size.x, p.y / size.y);
    for late in [1, 3] {
        for following in [false, true] {
            let mut engine = Engine::new(Settings::default(), 720.0, 1600.0);
            let mut follower = Follower::default();
            let mut path = vec![];
            let mut missed = 0;
            for (i, p) in pictures.iter().enumerate() {
                let time = (i + 1) as f64 / FPS;
                let mut cursor = None;
                if following {
                    let tip = follower.picture(Picture::new(p, w, h, w * 4).unwrap(), time);
                    missed += usize::from(tip.is_none());
                    cursor = tip
                        .and_then(|t| engine.follow(upright(t), time))
                        .map(|o| o.cursor);
                }
                if i >= late && i % late == 0 && !hands[i - late][0].x.is_nan() {
                    let raw = &hands[i - late];
                    let seen = (i - late + 1) as f64 / FPS;
                    let hand = Hand::from_camera(raw, size.x, size.y, Rotation::Deg0, true);
                    let palm = pixel(raw[WRIST]).distance(pixel(raw[MIDDLE_MCP]));
                    let tip = following
                        .then(|| follower.correct(pixel(raw[INDEX_TIP]), palm, seen))
                        .flatten()
                        .map(|t| (upright(t), time));
                    cursor = Some(engine.process_late(Some(&hand), seen, tip).cursor);
                }
                if let Some(c) = cursor.filter(|_| i > 45) {
                    path.push(Vec2::new(c.x * 720.0, c.y * 1600.0));
                }
            }
            // Without the slow natural sway: distance to the middle between the neighbours.
            let mut shake: Vec<f32> = path
                .windows(3)
                .map(|p| p[1].distance(p[0].lerp(p[2], 0.5)))
                .collect();
            shake.sort_by(f32::total_cmp);
            let sway = |f: fn(&Vec2) -> f32| {
                let v = path.iter().map(f);
                v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min)
            };
            println!(
                "{late} late, {:9}: shake median {:4.2} p95 {:4.2} longest {:5.2} px, range {:4.1} x {:4.1} px, not followed {missed}",
                if following { "following" } else { "detector" },
                shake[shake.len() / 2],
                shake[shake.len() * 95 / 100],
                shake[shake.len() - 1],
                sway(|p| p.x),
                sway(|p| p.y),
            );
        }
    }
}
