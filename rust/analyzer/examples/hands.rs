//! `hands libLiteRt.so finder.tflite points.tflite width height pictures.rgba out.txt [threads [photos]]`:
//! finds the hand in every picture and writes the points like the other examples read them.
use std::fmt::Write;
use std::time::Instant;
use tht_analyzer::{Analyzer, Runtime};
use tht_core::grain::Picture;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (args[4].parse().unwrap(), args[5].parse().unwrap());
    let runtime = Runtime::open(&args[1]).unwrap();
    let read = |i: usize| std::fs::read(&args[i]).unwrap();
    let threads = args.get(8).map_or(1, |t| t.parse().unwrap());
    let mut analyzer = Analyzer::new(&runtime, &read(2), &read(3), threads).unwrap();
    let mut out = format!("{w} {h}\n");
    let (mut times, mut found) = (vec![], 0);
    let bytes = read(6);
    for (i, p) in bytes.chunks_exact(w * h * 4).enumerate() {
        let picture = Picture::new(p, w, h, w * 4).unwrap();
        if args.len() > 9 {
            analyzer.forget();
        }
        let from = Instant::now();
        let hand = analyzer.find(picture, 0, i as f64 / 30.0).unwrap();
        times.push(from.elapsed().as_secs_f32() * 1000.0);
        match hand {
            Some(hand) => {
                found += 1;
                for p in hand.points {
                    write!(out, "{} {} ", p.x, p.y).unwrap();
                }
            }
            None => out += &"nan ".repeat(42),
        }
        out.pop();
        out += "\n";
    }
    std::fs::write(&args[7], out).unwrap();
    times.sort_by(f32::total_cmp);
    println!(
        "{found} of {} found, {:.1} ms, longest {:.1}, grain {:.1}",
        times.len(),
        times[times.len() / 2],
        times[times.len() - 1],
        analyzer.grain(),
    );
}
