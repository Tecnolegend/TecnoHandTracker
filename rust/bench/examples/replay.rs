//! `replay libLiteRt.so models.task points.tflite|- pictures.rgba times.txt ms [points.bin]`: plays a real video
//! (480x640, RGBA) through analyzer, follower and engine. Every detection takes `ms`. Writes what the
//! app would do in each picture.
use std::io::{Read, Write};
use tht_analyzer::{Analyzer, Runtime, package};
use tht_bench::scene::{HEIGHT, WIDTH};
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{INDEX_TIP, MIDDLE_MCP, WRIST};
use tht_core::{Engine, Event, Hand, Output, Rotation, Settings, Vec2};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = Runtime::open(&args[0]).unwrap();
    let models = std::fs::read(&args[1]).unwrap();
    let finder = package::file(&models, "hand_detector.tflite").unwrap();
    let points = match args[2].as_str() {
        "-" => package::file(&models, "hand_landmarks_detector.tflite")
            .unwrap()
            .to_vec(),
        path => std::fs::read(path).unwrap(),
    };
    let mut analyzer = Analyzer::new(&runtime, finder, &points, 2).unwrap();
    let mut video = std::fs::File::open(&args[3]).unwrap();
    let mut bytes = vec![0; WIDTH * HEIGHT * 4];
    let times: Vec<f64> = std::fs::read_to_string(&args[4])
        .unwrap()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    // Per picture its number, 21 points and 21 points in space, as 32-bit numbers.
    let mut points_to = args
        .get(6)
        .map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    let takes = args[5].parse::<f64>().unwrap() / 1000.0;
    let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let upright = |p: Vec2| Rotation::Deg0.upright(Vec2::new(p.x / size.x, p.y / size.y), true);
    let mut engine = Engine::new(Settings::default(), 720.0, 1600.0);
    let mut follower = Follower::default();
    let mut pending = None;
    let mut last = Output::default();
    let mut shown = String::from("-");
    let mut before = 0.0;
    let mut events = String::new();
    for (n, time) in times.into_iter().enumerate() {
        video.read_exact(&mut bytes).unwrap();
        let mut take = |out: Output| {
            if !matches!(out.event, Event::None | Event::Move) {
                events += &format!(" {:?}", out.event);
            }
            last = out;
        };
        if let Some((found, taken)) =
            pending.take_if(|p: &mut (Option<tht_analyzer::Found>, f64)| p.1 + takes <= time)
        {
            let hand = found
                .as_ref()
                .map(|f| {
                    Hand::from_camera(&f.points, size.x, size.y, Rotation::Deg0, true)
                        .with_space(&f.world)
                })
                .filter(Hand::is_valid);
            let tip = found.filter(|_| hand.is_some()).and_then(|f| {
                let pixel = |i: usize| Vec2::new(f.points[i].x * size.x, f.points[i].y * size.y);
                let palm = pixel(WRIST).distance(pixel(MIDDLE_MCP));
                let tip = follower.correct(pixel(INDEX_TIP), palm, taken)?;
                Some((upright(tip), before))
            });
            take(engine.process_late(hand.as_ref(), taken, tip));
            if !engine.sees_hand() {
                follower.forget();
            }
            shown = hand.map_or("no hand".into(), |h| {
                format!("{:?} pinch {:.2}", h.pose(), h.index_pinch())
            });
        }
        let picture = Picture::new(&bytes, WIDTH, HEIGHT, WIDTH * 4).unwrap();
        if let Some(tip) = follower.picture(picture, time)
            && let Some(out) = engine.follow(upright(tip), time)
        {
            take(out);
        }
        if pending.is_none() {
            let picture = Picture::new(&bytes, WIDTH, HEIGHT, WIDTH * 4).unwrap();
            let found = analyzer.find(picture, 0, time).unwrap();
            if let (Some(to), Some(f)) = (&mut points_to, &found) {
                let all = f.points.iter().flat_map(|p| [p.x, p.y]);
                for v in [n as f32]
                    .into_iter()
                    .chain(all)
                    .chain(f.world.iter().flatten().copied())
                {
                    to.write_all(&v.to_le_bytes()).unwrap();
                }
            }
            pending = Some((found, time));
        }
        println!(
            "{n} {time:.2} | {shown} | cursor {:.0},{:.0}{} | {:?} {:.1}{} |{events}",
            last.cursor.x * 720.0,
            last.cursor.y * 1600.0,
            if last.visible { "" } else { " hidden" },
            last.hold,
            last.hold_progress,
            if last.paused { " PAUSED" } else { "" },
        );
        events.clear();
        before = time;
    }
}
