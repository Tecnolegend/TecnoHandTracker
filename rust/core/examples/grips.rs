//! Prints the hand shapes that the app uses for clicking and scrolling, half made ones included.
//! The training data lacks them, see `training/README.md`.

use tht_core::pose::{Shape, blend};

fn main() {
    use Shape::*;
    for (from, to) in [
        (Point, IndexPinch),
        (Point, MiddlePinch),
        (Point, RingPinch),
        (MiddlePinch, IndexPinch),
        (RingPinch, IndexPinch),
    ] {
        for i in 0..=8 {
            let points = blend(from, to, i as f32 / 8.0);
            let line: Vec<_> = points.iter().map(|p| format!("{} {}", p.x, p.y)).collect();
            println!("{}", line.join(" "));
        }
    }
}
