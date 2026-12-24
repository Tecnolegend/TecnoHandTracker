//! `run libLiteRt.so models.task [points.tflite|-] [threads] [slower]`: the benchmark on this
//! computer. `slower` multiplies the measured time, to see what a slower phone would do; `=40` takes 40 ms for
//! every picture, which makes the result repeatable. A last number picks one scene.
//!
//! `run pipe` lets another program detect: per picture it writes the time in seconds (8 bytes) and the
//! RGBA pixels, and reads back the seconds it took, whether there was a hand, and 21 points and
//! 21 points in space as 32-bit numbers. A new scene starts with time 0 and no pixels.
use std::io::{Read, Write, stdin, stdout};
use std::time::Instant;
use tht_analyzer::{Analyzer, Runtime, package};
use tht_bench::scene::{HEIGHT, SCENES, WIDTH};
use tht_bench::{Next, Points, Run, summary};
use tht_core::Vec2;
use tht_core::grain::Picture;

type Detect = Box<dyn FnMut(&Run, bool) -> (Option<Points>, f64)>;

/// What a phone would need, see above.
fn on_phone(took: f64, slower: &str) -> f64 {
    match slower.strip_prefix('=') {
        Some(ms) => ms.parse::<f64>().unwrap() / 1000.0,
        None => took * slower.parse::<f64>().unwrap(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut detect: Detect = if args[0] == "pipe" {
        let slower = args.get(1).cloned().unwrap_or_else(|| "1".into());
        Box::new(move |run, is_new| {
            let mut out = stdout().lock();
            if is_new {
                out.write_all(&0f64.to_le_bytes()).unwrap();
            }
            out.write_all(&run.time().to_le_bytes()).unwrap();
            out.write_all(run.picture()).unwrap();
            out.flush().unwrap();
            let mut bytes = [0; (2 + 21 * 5) * 4];
            stdin().read_exact(&mut bytes).unwrap();
            let v: Vec<f32> = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let points = std::array::from_fn(|i| Vec2::new(v[2 + i * 2], v[3 + i * 2]));
            let space = std::array::from_fn(|i| std::array::from_fn(|c| v[44 + i * 3 + c]));
            (
                (v[1] > 0.0).then_some((points, space)),
                on_phone(f64::from(v[0]), &slower),
            )
        })
    } else {
        let runtime = Runtime::open(&args[0]).unwrap();
        let models = std::fs::read(&args[1]).unwrap();
        let finder = package::file(&models, "hand_detector.tflite").unwrap();
        let points = match args.get(2).filter(|p| *p != "-") {
            Some(path) => std::fs::read(path).unwrap(),
            None => package::file(&models, "hand_landmarks_detector.tflite")
                .unwrap()
                .to_vec(),
        };
        let threads = args.get(3).map_or(2, |t| t.parse().unwrap());
        let slower = args.get(4).cloned().unwrap_or_else(|| "1".into());
        let mut analyzer = Analyzer::new(&runtime, finder, &points, threads).unwrap();
        Box::new(move |run, is_new| {
            if is_new {
                analyzer.forget();
            }
            let picture = Picture::new(run.picture(), WIDTH, HEIGHT, WIDTH * 4).unwrap();
            let from = Instant::now();
            let found = analyzer.find(picture, 0, run.time()).unwrap();
            let took = from.elapsed().as_secs_f64();
            // `x25` counts 25 ms every time a model runs.
            let seconds = match slower.strip_prefix('x') {
                Some(ms) => f64::from(analyzer.looks()) * ms.parse::<f64>().unwrap() / 1000.0,
                None => on_phone(took, &slower),
            };
            (found.map(|f| (f.points, f.world)), seconds)
        })
    };
    // To plot or replay the cursor elsewhere.
    let mut trace = std::env::var("TRACE")
        .ok()
        .map(|path| std::fs::File::create(path).unwrap());
    let mut results = vec![];
    eprintln!(
        "scene              |  found  exact wrong | tip med  p95 | cursor med  p95  jerk on icon | actions"
    );
    let only: Option<usize> = args.get(5).map(|s| s.parse().unwrap());
    for scene in (0..SCENES.len()).filter(|s| only.is_none_or(|o| o == *s)) {
        let mut run = Run::new(scene);
        let mut is_new = true;
        loop {
            match run.go_on() {
                Next::Done => break,
                Next::Wait => {}
                Next::Detect => {
                    let (hand, seconds) = detect(&run, std::mem::take(&mut is_new));
                    run.detected(hand, seconds);
                }
            }
        }
        if let Some(trace) = &mut trace {
            for s in run.samples() {
                let (at, c) = ((s.ready, s.taken), s.cursor);
                writeln!(
                    trace,
                    "{scene} s {:.5} {:.5} {:.2} {:.2}",
                    at.0, at.1, c.x, c.y
                )
                .unwrap();
            }
            for n in 0..SCENES[scene].pictures {
                let p = run.ideal(n);
                writeln!(trace, "{scene} t {n} {:.2} {:.2}", p.x, p.y).unwrap();
            }
        }
        let r = run.finish();
        let percent = |a: u32, b: u32| a as f32 * 100.0 / b.max(1) as f32;
        eprintln!(
            "{:18} | {:5.1}% {:5.1}% {:5} | {:6.1}% {:4.1}% | {:7.0} {:6.0} {:5.0} {:6.1}% | {}{} wrong",
            r.name,
            percent(r.found, r.there),
            percent(r.exact, r.there),
            r.wrong,
            r.tip_median,
            r.tip_p95,
            r.cursor_median,
            r.cursor_p95,
            r.jerk_p95,
            percent(r.on_icon, r.watched),
            match (r.gesture, r.task) {
                (Some(true), _) => format!("yes {:.1} s, ", r.gesture_after),
                (Some(false), _) => "NO, ".into(),
                (_, Some(t)) if t.reached == 0 => format!("0 of {} targets, ", t.missed),
                (_, Some(t)) => {
                    let each = t.seconds / t.reached as f32;
                    let all = t.reached + t.missed;
                    format!("{} of {all} targets, {each:.2} s each, ", t.reached)
                }
                _ => String::new(),
            },
            r.false_actions,
        );
        results.push(r);
    }
    eprintln!("{:?}", summary(&results));
}
