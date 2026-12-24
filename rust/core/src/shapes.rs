//! A trained network that tells the held shapes from everything else a hand does.
//! `training/README.md` says how it was made and with which data.

use crate::Vec2;
use crate::hand::landmark::{COUNT, INDEX_MCP, MIDDLE_MCP, PINKY_MCP, WRIST};

const INPUTS: usize = COUNT * 2;
const FIRST: usize = 256;
const SECOND: usize = 256;
const THIRD: usize = 160;
const FOURTH: usize = 32;
/// None of the shapes, palm, victory, fist, thumb up.
pub const CLASSES: usize = 5;
const WEIGHTS: usize = (INPUTS + 1) * FIRST
    + (FIRST + 1) * SECOND
    + (SECOND + 1) * THIRD
    + (THIRD + 1) * FOURTH
    + (FOURTH + 1) * CLASSES;

const BYTES: &[u8; WEIGHTS * 4] = include_bytes!("shapes.bin");
#[allow(long_running_const_eval)] // Half a second, once per build.
static NETWORK: [f32; WEIGHTS] = {
    let mut out = [0.0; WEIGHTS];
    let mut i = 0;
    while i < WEIGHTS {
        let b = i * 4;
        out[i] = f32::from_le_bytes([BYTES[b], BYTES[b + 1], BYTES[b + 2], BYTES[b + 3]]);
        i += 1;
    }
    out
};

/// Adds up in eight lanes, which lets the compiler use the vector unit.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a, a_rest) = a.as_chunks::<8>();
    let (b, b_rest) = b.as_chunks::<8>();
    let mut sums = [0.0; 8];
    for (a, b) in a.iter().zip(b) {
        for i in 0..8 {
            sums[i] += a[i] * b[i];
        }
    }
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(a, b)| a * b).sum();
    sums.iter().sum::<f32>() + rest
}

/// Returns the outputs and the weights of the layers after this one.
fn layer<const O: usize>(input: &[f32], weights: &'static [f32]) -> ([f32; O], &'static [f32]) {
    let (weights, rest) = weights.split_at(input.len() * O);
    let (bias, rest) = rest.split_at(O);
    let mut out = [0.0; O];
    for ((o, w), b) in out.iter_mut().zip(weights.chunks(input.len())).zip(bias) {
        *o = b + dot(w, input);
    }
    (out, rest)
}

/// How sure the network is of each class, adding up to 1. `points` have the same scale in both
/// directions. All zero if there is no usable hand.
pub fn classify(points: &[Vec2; COUNT]) -> [f32; CLASSES] {
    let palm = points[WRIST]
        .distance(points[MIDDLE_MCP])
        .max(points[INDEX_MCP].distance(points[PINKY_MCP]) * 1.3);
    let middle = points[WRIST].lerp(points[MIDDLE_MCP], 0.5);
    let mut input = [0.0; INPUTS];
    for (i, p) in input.as_chunks_mut::<2>().0.iter_mut().zip(points) {
        let p = *p - middle;
        *i = [p.x / palm, p.y / palm];
    }
    let (first, rest) = layer::<FIRST>(&input, &NETWORK);
    let (second, rest) = layer::<SECOND>(&first.map(|v| v.max(0.0)), rest);
    let (third, rest) = layer::<THIRD>(&second.map(|v| v.max(0.0)), rest);
    let (fourth, rest) = layer::<FOURTH>(&third.map(|v| v.max(0.0)), rest);
    let (scores, _) = layer::<CLASSES>(&fourth.map(|v| v.max(0.0)), rest);
    let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sure = scores.map(|s| (s - top).exp());
    let total: f32 = sure.iter().sum();
    if total.is_finite() {
        sure.map(|s| s / total)
    } else {
        [0.0; CLASSES]
    }
}
