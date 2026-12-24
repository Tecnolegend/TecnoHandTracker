//! Removes the grain of dim camera pictures. The hand detector is easily confused by it: it loses
//! hands that people still see clearly. In good light the picture stays as it is, because any
//! blur makes small hands harder to find.

/// Bytes of a pixel: red, green, blue, unused.
const PIXEL: usize = 4;
/// Grain in brightness steps (0 to 255) from which blurring starts and is strongest.
const FROM: f32 = 3.0;
const FULL: f32 = 12.0;
/// Standard deviation of the blur in pixels.
const LEAST: f32 = 0.6;
const MOST: f32 = 1.6;
const REACH: usize = 3;

/// A picture whose rows may be padded.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub bytes: &'a [u8],
    pub width: usize,
    pub height: usize,
    /// Bytes from one row to the next.
    pub stride: usize,
}

impl<'a> Picture<'a> {
    pub fn new(bytes: &'a [u8], width: usize, height: usize, stride: usize) -> Option<Self> {
        let row = width.checked_mul(PIXEL)?;
        let needed = stride
            .checked_mul(height.checked_sub(1)?)?
            .checked_add(row)?;
        (width > 2 * REACH && height > 2 * REACH && stride >= row && bytes.len() >= needed)
            .then_some(Self {
                bytes,
                width,
                height,
                stride,
            })
    }

    fn row(&self, y: usize) -> &'a [u8] {
        &self.bytes[y * self.stride..][..self.width * PIXEL]
    }

    /// Standard deviation of the grain. Edges and slopes cancel out (Immerkaer 1996), and the
    /// median ignores fine structures like hair.
    pub fn grain(&self) -> f32 {
        const BINS: usize = 512;
        let mut counts = [0u32; BINS];
        let mut total = 0;
        for y in (1..self.height - 1).step_by(6) {
            let [a, b, c] = [y - 1, y, y + 1].map(|y| self.row(y));
            for x in (1..self.width - 1).step_by(3) {
                let green = |row: &[u8], x: usize| i32::from(row[x * PIXEL + 1]);
                let corners = green(a, x - 1) + green(a, x + 1) + green(c, x - 1) + green(c, x + 1);
                let sides = green(a, x) + green(c, x) + green(b, x - 1) + green(b, x + 1);
                let rough = (corners - 2 * sides + 4 * green(b, x)).unsigned_abs() as usize;
                counts[rough.min(BINS - 1)] += 1;
                total += 1;
            }
        }
        let mut seen = 0;
        let median = counts.iter().position(|n| {
            seen += n;
            seen * 2 >= total
        });
        median.unwrap_or(0) as f32 / (0.6745 * 6.0)
    }
}

#[derive(Default)]
pub struct Cleaner {
    line: Vec<u8>,
}

impl Cleaner {
    pub const fn new() -> Self {
        Self { line: Vec::new() }
    }

    /// Writes the picture to `out` without padding, and without grain if there was any. Returns
    /// how much there was. `out` has to hold all pixels.
    pub fn clean(&mut self, picture: Picture, out: &mut [u8]) -> f32 {
        let row = picture.width * PIXEL;
        let grain = picture.grain();
        let rows = out.chunks_exact_mut(row).take(picture.height).enumerate();
        if grain < FROM {
            for (y, to) in rows {
                to.copy_from_slice(picture.row(y));
            }
            return grain;
        }
        let part = ((grain - FROM) / (FULL - FROM)).min(1.0);
        let weights = kernel(LEAST + (MOST - LEAST) * part);
        let edge = REACH * PIXEL;
        // Allocates only for the first picture.
        self.line.resize(row + 2 * edge, 0);
        for (y, to) in rows {
            let near: [&[u8]; 2 * REACH + 1] = std::array::from_fn(|i| {
                picture.row((y + i).saturating_sub(REACH).min(picture.height - 1))
            });
            blend(near, weights, &mut self.line[edge..edge + row]);
            for i in 0..edge {
                self.line[i] = self.line[edge + i % PIXEL];
                self.line[edge + row + i] = self.line[edge + row - PIXEL + i % PIXEL];
            }
            let line = &self.line;
            blend(
                std::array::from_fn(|i| &line[i * PIXEL..][..row]),
                weights,
                to,
            );
        }
        grain
    }
}

/// One half of a bell curve, the middle first. All together add up to 256.
fn kernel(deviation: f32) -> [u16; REACH + 1] {
    let bell: [f32; REACH + 1] =
        std::array::from_fn(|i| (-((i * i) as f32) / (2.0 * deviation * deviation)).exp());
    let total = bell[0] + 2.0 * bell[1..].iter().sum::<f32>();
    let mut out = bell.map(|b| (b / total * 256.0).round() as u16);
    out[0] = 256 - 2 * out[1..].iter().sum::<u16>();
    out
}

/// Simple enough for the compiler to use the vector unit.
fn blend(from: [&[u8]; 2 * REACH + 1], weights: [u16; REACH + 1], to: &mut [u8]) {
    let from = from.map(|f| &f[..to.len()]);
    for i in 0..to.len() {
        let at = |k: usize| u16::from(from[k][i]);
        let sum = at(3) * weights[0]
            + (at(2) + at(4)) * weights[1]
            + (at(1) + at(5)) * weights[2]
            + (at(0) + at(6)) * weights[3];
        to[i] = ((sum + 128) >> 8) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 160;
    const H: usize = 120;
    const STRIDE: usize = W * PIXEL + 12;

    /// Half dark, half bright, with grain of about `deviation`.
    fn picture(deviation: f32) -> Vec<u8> {
        let mut seed = 1u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 - 0.5
        };
        let mut out = vec![0; STRIDE * H];
        for y in 0..H {
            for x in 0..W * PIXEL {
                let base = if x / PIXEL < W / 2 { 60.0 } else { 180.0 };
                let noise: f32 = (0..12).map(|_| random()).sum();
                out[y * STRIDE + x] = (base + noise * deviation).round() as u8;
            }
        }
        out
    }

    fn clean(bytes: &[u8]) -> (f32, Vec<u8>) {
        let mut out = vec![0; W * H * PIXEL];
        let picture = Picture::new(bytes, W, H, STRIDE).unwrap();
        (Cleaner::default().clean(picture, &mut out), out)
    }

    #[test]
    fn clear_pictures_stay_exactly_the_same() {
        let from = picture(1.0);
        let (grain, out) = clean(&from);
        assert!(grain < 1.5, "{grain}");
        for y in 0..H {
            let row = W * PIXEL;
            assert_eq!(out[y * row..][..row], from[y * STRIDE..][..row]);
        }
    }

    #[test]
    fn grain_goes_and_edges_stay() {
        let (grain, out) = clean(&picture(15.0));
        assert!((grain - 15.0).abs() < 2.0, "{grain}");
        let packed = Picture::new(&out, W, H, W * PIXEL).unwrap();
        assert!(packed.grain() < 2.0, "{}", packed.grain());
        let at = |x: usize| f32::from(packed.row(60)[x * PIXEL]);
        assert!((at(20) - 60.0).abs() < 12.0 && (at(140) - 180.0).abs() < 12.0);
        assert!((at(W / 2 - 4) - 60.0).abs() < 15.0 && (at(W / 2 + 3) - 180.0).abs() < 15.0);
    }

    #[test]
    fn wrong_sizes_are_refused() {
        let bytes = [0; 1000];
        assert!(Picture::new(&bytes, 20, 20, 80).is_none());
        assert!(Picture::new(&bytes, 10, 10, 20).is_none());
        assert!(Picture::new(&bytes, 0, 0, 0).is_none());
        assert!(Picture::new(&bytes, 10, 10, 40).is_some());
    }
}
