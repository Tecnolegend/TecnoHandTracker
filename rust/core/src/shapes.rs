//! A small trained network that tells the held shapes from everything else a hand does.
//! `training/README.md` says how it was made and with which data.

use crate::Vec2;
use crate::hand::landmark::{COUNT, INDEX_MCP, MIDDLE_MCP, PINKY_MCP, WRIST};

const INPUTS: usize = COUNT * 2;
const FIRST: usize = 48;
const SECOND: usize = 32;
/// None of the shapes, palm, victory, fist, thumb up.
pub const CLASSES: usize = 5;
const WEIGHTS: usize = (INPUTS + 1) * FIRST + (FIRST + 1) * SECOND + (SECOND + 1) * CLASSES;

const BYTES: &[u8; WEIGHTS * 4] = include_bytes!("shapes.bin");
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

/// Returns the outputs and the weights of the layers after this one.
fn layer<const O: usize>(input: &[f32], weights: &'static [f32]) -> ([f32; O], &'static [f32]) {
    let (weights, rest) = weights.split_at(input.len() * O);
    let (bias, rest) = rest.split_at(O);
    let mut out = [0.0; O];
    for ((o, w), b) in out.iter_mut().zip(weights.chunks(input.len())).zip(bias) {
        *o = b + w.iter().zip(input).map(|(w, x)| w * x).sum::<f32>();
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
    let (scores, _) = layer::<CLASSES>(&second.map(|v| v.max(0.0)), rest);
    let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sure = scores.map(|s| (s - top).exp());
    let total: f32 = sure.iter().sum();
    if total.is_finite() {
        sure.map(|s| s / total)
    } else {
        [0.0; CLASSES]
    }
}
