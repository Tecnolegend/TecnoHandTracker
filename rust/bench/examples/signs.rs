//! `signs libLiteRt.so models.task points.tflite|- pictures.rgba...`: every picture (480x640, RGBA) shows a hand sign and is
//! looked at for two seconds. What does the phone do? Names what the network saw when nothing happened.
use std::collections::BTreeMap;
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
    for path in &args[3..] {
        let bytes = std::fs::read(path).unwrap();
        let (mut all, mut found, mut seen) = (0, 0, BTreeMap::<String, u32>::new());
        for picture in bytes.as_chunks::<{ WIDTH * HEIGHT * 4 }>().0 {
            all += 1;
            analyzer.forget();
            let mut engine = Engine::new(Settings::default(), 720.0, 1600.0);
            let (mut hand, mut fired) = (None, None);
            for i in 0..60 {
                let time = 1.0 + f64::from(i) / 30.0;
                // The same picture gives the same points after a few times.
                if i < 5 {
                    let picture = Picture::new(picture, WIDTH, HEIGHT, WIDTH * 4).unwrap();
                    hand = analyzer.find(picture, 0, time).unwrap().map(|f| {
                        Hand::from_camera(
                            &f.points,
                            WIDTH as f32,
                            HEIGHT as f32,
                            Rotation::Deg0,
                            true,
                        )
                        .with_space(&f.world)
                    });
                }
                if let Event::Trigger(action) = engine.process(hand.as_ref(), time).event {
                    fired.get_or_insert(action);
                }
            }
            found += u32::from(hand.is_some());
            let what = match (hand, fired) {
                (None, _) => "no hand".into(),
                (_, Some(action)) => format!("{action:?}"),
                (Some(hand), None) => format!("nothing, looks like {:?}", hand.pose()),
            };
            *seen.entry(what).or_default() += 1;
        }
        println!("{path}: {all} pictures, hand in {found}: {seen:?}");
    }
}
