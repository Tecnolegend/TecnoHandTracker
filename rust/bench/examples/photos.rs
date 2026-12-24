//! `photos libLiteRt.so models.task points.tflite|- pictures.rgba`: finds the hand in every picture (480x640, RGBA).
//! Prints 42 numbers for each, x and y in pixels, or an empty line. Used by `photos.py`.
use tht_analyzer::{Analyzer, Runtime, package};
use tht_bench::scene::{HEIGHT, WIDTH};
use tht_core::grain::Picture;

/// A camera would show the hand more than once, too.
const LOOKS: usize = 3;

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
    for picture in bytes.as_chunks::<{ WIDTH * HEIGHT * 4 }>().0 {
        analyzer.forget();
        let picture = Picture::new(picture, WIDTH, HEIGHT, WIDTH * 4).unwrap();
        let mut found = None;
        for look in 0..LOOKS {
            found = analyzer.find(picture, 0, 1.0 + look as f64 / 30.0).unwrap();
        }
        let line: Vec<String> = found
            .iter()
            .flat_map(|f| f.points)
            .map(|p| format!("{:.2} {:.2}", p.x * WIDTH as f32, p.y * HEIGHT as f32))
            .collect();
        println!("{}", line.join(" "));
    }
}
