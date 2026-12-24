//! Measures how well `flow` replaces a slow detector on a recording: `follow pictures.rgba tips.txt`.
//! Every line of the text has the tip's x and y and the palm's length in pixels, or "nan".
use std::time::Instant;
use tht_core::Vec2;
use tht_core::flow::Follower;
use tht_core::grain::Picture;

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
    let tips: Vec<(Vec2, f32)> = lines
        .map(|l| {
            let v: Vec<f32> = l.split(' ').map(|v| v.parse().unwrap()).collect();
            (Vec2::new(v[0], v[1]), v[2])
        })
        .collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let pictures: Vec<&[u8]> = bytes.chunks_exact(w * h * 4).collect();
    for late in 1..=4 {
        let mut f = Follower::default();
        let (mut hold, mut follow, mut longest) = (vec![], vec![], 0.0f64);
        let (mut lost, mut total) = (0, 0.0);
        let mut last: Option<Vec2> = None;
        let mut fell: Option<Vec2> = None;
        for (i, p) in pictures.iter().enumerate() {
            let begin = Instant::now();
            f.picture(Picture::new(p, w, h, w * 4).unwrap(), i as f64);
            if i >= late && i % late == 0 {
                let (tip, palm) = tips[i - late];
                if !tip.x.is_nan() {
                    f.correct(tip, palm, (i - late) as f64);
                    last = Some(tip);
                }
            }
            let ms = begin.elapsed().as_secs_f64() * 1000.0;
            longest = longest.max(ms);
            total += ms;
            let (truth, palm) = tips[i];
            let (Some(last), false) = (last, truth.x.is_nan()) else {
                continue;
            };
            lost += usize::from(f.tip().is_none());
            fell = f.tip().or(fell);
            hold.push(last.distance(truth) / palm * 100.0);
            follow.push(f.tip().unwrap_or(last).distance(truth) / palm * 100.0);
        }
        let show = |v: &mut Vec<f32>| {
            v.sort_by(f32::total_cmp);
            format!(
                "mean {:4.1} median {:4.1} p95 {:4.1}",
                v.iter().sum::<f32>() / v.len() as f32,
                v[v.len() / 2],
                v[v.len() * 95 / 100]
            )
        };
        println!(
            "{late} late | detector only {} | followed {} | not followed {lost} of {} | {:.2} ms, longest {longest:.2}",
            show(&mut hold),
            show(&mut follow),
            follow.len(),
            total / pictures.len() as f64
        );
    }
}
