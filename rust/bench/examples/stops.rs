//! `stops pictures.rgba points.bin`: a real picture of a pointing hand is moved and stops suddenly. How far does the
//! follower slide on? The detector is perfect but late.
use std::io::{Read, Seek, SeekFrom};
use tht_core::Vec2;
use tht_core::flow::Follower;
use tht_core::grain::Picture;
use tht_core::landmark::{INDEX_TIP, MIDDLE_MCP, WRIST};
const W: usize = 480;
const H: usize = 640;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut video = std::fs::File::open(&args[0]).unwrap();
    let raw = std::fs::read(&args[1]).unwrap();
    let all: Vec<f32> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let rows = all.as_chunks::<{ 1 + 42 + 63 }>().0;
    let mut shot = vec![0; W * H * 4];
    let mut moved = vec![0; W * H * 4];
    for speed in [8.0f32, 12.0, 16.0, 24.0] {
        for late in [1usize, 2] {
            let (mut worst, mut after) = (vec![], vec![]);
            for row in rows.iter().skip(20).step_by(rows.len() / 24) {
                video
                    .seek(SeekFrom::Start(row[0] as u64 * shot.len() as u64))
                    .unwrap();
                video.read_exact(&mut shot).unwrap();
                let at = |i: usize| Vec2::new(row[1 + 2 * i] * W as f32, row[2 + 2 * i] * H as f32);
                let (tip, palm) = (at(INDEX_TIP), at(WRIST).distance(at(MIDDLE_MCP)));
                if tip.x < 120.0 || tip.x > 360.0 || tip.y < 60.0 || tip.y > 580.0 {
                    continue;
                }
                let way = |n: usize| (n.min(8) as f32 * speed).round() - (4.0 * speed).round();
                let mut f = Follower::default();
                let (mut high, mut sum) = (0.0f32, 0.0);
                for n in 0..20 {
                    let by = way(n) as isize;
                    for y in 0..H {
                        for x in 0..W {
                            let from = (x as isize - by).clamp(0, W as isize - 1) as usize;
                            let (a, b) = ((y * W + x) * 4, (y * W + from) * 4);
                            moved[a..a + 4].copy_from_slice(&shot[b..b + 4]);
                        }
                    }
                    let time = n as f64 / 30.0;
                    f.picture(Picture::new(&moved, W, H, W * 4).unwrap(), time);
                    if n >= late {
                        f.correct(
                            tip + Vec2::new(way(n - late), 0.0),
                            palm,
                            (n - late) as f64 / 30.0,
                        );
                    }
                    if n > 8
                        && let Some(t) = f.tip()
                    {
                        let e = t.x - tip.x - way(n);
                        high = high.max(e.abs());
                        sum += e.abs();
                    }
                }
                worst.push(high);
                after.push(sum / 11.0);
            }
            worst.sort_by(f32::total_cmp);
            println!(
                "{speed} px per picture, detector {late} late: slides on {:.1} px median, {:.1} worst, mean {:.1} ({} hands)",
                worst[worst.len() / 2],
                worst[worst.len() - 1],
                after.iter().sum::<f32>() / after.len() as f32,
                worst.len()
            );
        }
    }
}
