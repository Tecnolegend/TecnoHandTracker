//! How far the cursor is from where the finger really points: `truth pictures.rgba landmarks.txt
//! true.txt`, for pictures in which the true place of every landmark is known. Errors are in
//! pixels of a 720x1600 screen, compared with a perfect detector that needs no time.
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Engine, Hand, Rotation, Settings, Vec2};

const FPS: f64 = 30.0;

fn hands(path: &str, skip: usize) -> Vec<Option<[Vec2; 21]>> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .skip(skip)
        .map(|l| {
            let v: Vec<f32> = l.split(' ').map(|v| v.parse().unwrap()).collect();
            (!v[0].is_nan()).then(|| std::array::from_fn(|i| Vec2::new(v[i * 2], v[i * 2 + 1])))
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[2]).unwrap();
    let size: Vec<usize> = text
        .lines()
        .next()
        .unwrap()
        .split(' ')
        .map(|v| v.parse().unwrap())
        .collect();
    let (w, h) = (size[0], size[1]);
    let size = Vec2::new(w as f32, h as f32);
    let (seen, truth) = (hands(&args[2], 1), hands(&args[3], 0));
    let bytes = std::fs::read(&args[1]).unwrap();
    let pictures: Vec<&[u8]> = bytes.chunks_exact(w * h * 4).collect();
    let pixel = |p: Vec2| Vec2::new(p.x * size.x, p.y * size.y);
    let upright = |p: Vec2| Vec2::new(1.0 - p.x / size.x, p.y / size.y);
    let settings = Settings::default();
    let ideal: Vec<Vec2> = truth
        .iter()
        .map(|t| {
            let tip = t.unwrap()[INDEX_TIP];
            let p = settings
                .active_area()
                .map(Vec2::new(1.0 - tip.x, tip.y), settings.sensitivity);
            Vec2::new(p.x.clamp(0.0, 1.0) * 720.0, p.y.clamp(0.0, 1.0) * 1600.0)
        })
        .collect();
    for late in [1usize, 3] {
        for following in [false, true] {
            let mut engine = Engine::new(settings.clone(), 720.0, 1600.0);
            let mut follower = Follower::default();
            let (mut off, mut lost_way, mut cursor, mut path) = (vec![], vec![], None, vec![]);
            for (i, p) in pictures.iter().enumerate() {
                let time = (i + 1) as f64 / FPS;
                if following {
                    let tip = follower.picture(Picture::new(p, w, h, w * 4).unwrap(), time);
                    if let Some(o) = tip.and_then(|t| engine.follow(upright(t), time)) {
                        cursor = Some(o.cursor);
                    }
                }
                if i >= late && i % late == 0 {
                    let then = (i - late + 1) as f64 / FPS;
                    let raw = seen[i - late].as_ref();
                    let hand =
                        raw.map(|r| Hand::from_camera(r, size.x, size.y, Rotation::Deg0, true));
                    let tip = raw.filter(|_| following).and_then(|r| {
                        let palm = pixel(r[WRIST]).distance(pixel(r[MIDDLE_MCP]));
                        follower.correct(pixel(r[INDEX_TIP]), palm, then)
                    });
                    let tip = tip.map(|t| (upright(t), time));
                    cursor = Some(engine.process_late(hand.as_ref(), then, tip).cursor);
                }
                if i > 20 {
                    if let Some(c) = cursor {
                        let c = Vec2::new(c.x * 720.0, c.y * 1600.0);
                        off.push(c.distance(ideal[i]));
                        path.push(c);
                    }
                    if let (true, Some(tip)) = (following, follower.tip()) {
                        let t = truth[i].unwrap();
                        let palm = pixel(t[WRIST]).distance(pixel(t[MIDDLE_MCP]));
                        lost_way.push(tip.distance(pixel(t[INDEX_TIP])) / palm * 100.0);
                    }
                }
            }
            let mut jolt: Vec<f32> = path
                .windows(3)
                .map(|p| p[1].distance(p[0].lerp(p[2], 0.5)))
                .collect();
            let at = |v: &mut Vec<f32>, share: f32| {
                v.sort_by(f32::total_cmp);
                v.get((v.len() as f32 * share) as usize)
                    .copied()
                    .unwrap_or(f32::NAN)
            };
            println!(
                "{late} late, {:9}: cursor off median {:5.1} p95 {:5.1}, jolt p95 {:5.1} | follower off median {:4.1} p95 {:5.1} % of a palm, {} of {}",
                if following { "following" } else { "detector" },
                at(&mut off, 0.5),
                at(&mut off, 0.95),
                at(&mut jolt, 0.95),
                at(&mut lost_way, 0.5),
                at(&mut lost_way, 0.95),
                lost_way.len(),
                pictures.len() - 21,
            );
        }
    }
}
