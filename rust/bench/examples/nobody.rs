//! `nobody libLiteRt.so models.task points.tflite|- pictures.rgba each skip`: `each` pictures (480x640, RGBA) in a row
//! belong together. After the first `skip`, how often does the cursor show, move or do something?
use tht_analyzer::{Analyzer, Runtime, package};
use tht_bench::scene::{HEIGHT, WIDTH};
use tht_core::grain::Picture;
use tht_core::{Engine, Event, Hand, Rotation, Settings};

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
    let mut analyzer = Analyzer::new(&runtime, finder, &points, 1).unwrap();
    let bytes = std::fs::read(&args[3]).unwrap();
    let (each, skip): (usize, usize) = (args[4].parse().unwrap(), args[5].parse().unwrap());
    let (mut all, mut found, mut shown, mut groups, mut events) = (0, 0, 0, vec![], 0);
    for (g, group) in bytes.chunks_exact(WIDTH * HEIGHT * 4 * each).enumerate() {
        analyzer.forget();
        let mut engine = Engine::new(Settings::default(), 720.0, 1600.0);
        for (i, picture) in group
            .as_chunks::<{ WIDTH * HEIGHT * 4 }>()
            .0
            .iter()
            .enumerate()
        {
            let time = 1.0 + i as f64 / 30.0;
            let picture = Picture::new(picture, WIDTH, HEIGHT, WIDTH * 4).unwrap();
            let f = analyzer.find(picture, 0, time).unwrap();
            let hand = f.as_ref().map(|f| {
                Hand::from_camera(&f.points, WIDTH as f32, HEIGHT as f32, Rotation::Deg0, true)
                    .with_space(&f.world)
            });
            let before = engine.process(None, 0.0).cursor;
            let out = engine.process(hand.as_ref(), time);
            if i < skip {
                continue;
            }
            all += 1;
            found += usize::from(hand.is_some());
            events += usize::from(!matches!(out.event, Event::None | Event::Move));
            if hand.is_some() && out.visible && out.cursor.distance(before) > 0.0 {
                shown += 1;
                groups.push(g);
            }
            if std::env::var("SURE").is_ok()
                && let Some(f) = &f
            {
                println!("{g} {i} sure {:.3}", f.sure);
            }
        }
    }
    groups.dedup();
    println!(
        "{all} pictures: hand in {found}, cursor moved in {shown}, events {events}, groups {groups:?}"
    );
}
