//! Two to one and back. A reverb tail and a band in a hall have nothing up top worth twice the work, so they run at
//! half the rate; this is what gets them there and home again without folding the top of the spectrum back down.

use crate::dsp::{BLOCK, Buf};

/// The outer half of a 31-tap halfband (Kaiser, beta 5), outermost first; the middle tap is a half and the rest are
/// nought. Flat to 0.19 of the full rate, 54 dB down from 0.31.
const H: [f32; 8] = [-0.000_779_1, 0.002_944_9, -0.007_204_4, 0.014_675_8, -0.027_254_9, 0.049_363_8, -0.096_968_8, 0.315_196_3];

/// One block at half the rate in, two at the full rate out.
#[derive(Clone, Copy, Default)]
pub struct Up { past: [f32; 15] }
impl Up {
    pub fn run(&mut self, x: &Buf, out: &mut [f32; 2 * BLOCK]) {
        let mut line = [0.; 15 + BLOCK];
        line[..15].copy_from_slice(&self.past);
        line[15..].copy_from_slice(x);
        for m in 0..BLOCK {
            let at = m + 15;
            let mut s = 0.;
            for (k, h) in H.iter().enumerate() { s += h * (line[at - k] + line[at - 15 + k]); }
            out[2 * m] = 2. * s;
            out[2 * m + 1] = line[at - 7];
        }
        self.past.copy_from_slice(&line[BLOCK..]);
    }
}

/// Two blocks at the full rate in, one at half the rate out.
#[derive(Clone, Copy)]
pub struct Down { past: [f32; 30] }
impl Default for Down { fn default() -> Self { Down { past: [0.; 30] } } }
impl Down {
    pub fn run(&mut self, x: &[f32; 2 * BLOCK], out: &mut Buf) {
        let mut line = [0.; 30 + 2 * BLOCK];
        line[..30].copy_from_slice(&self.past);
        line[30..].copy_from_slice(x);
        for (m, y) in out.iter_mut().enumerate() {
            let at = 30 + 2 * m + 1;
            let mut s = 0.5 * line[at - 15];
            for (k, h) in H.iter().enumerate() { s += h * (line[at - 2 * k] + line[at - 30 + 2 * k]); }
            *y = s;
        }
        self.past.copy_from_slice(&line[2 * BLOCK..]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A tone low enough comes through both ways at the same level, and the rate's own top is gone.
    #[test]
    fn there_and_back() {
        let (mut d, mut u) = (Down::default(), Up::default());
        let tone = |f: f32| {
            let (mut d, mut u, mut peak) = (d, u, 0f32);
            for b in 0..64 {
                let x: [f32; 2 * BLOCK] = std::array::from_fn(|i| ((b * 2 * BLOCK + i) as f32 * f * std::f32::consts::TAU).sin());
                let (mut h, mut y) = ([0.; BLOCK], [0.; 2 * BLOCK]);
                d.run(&x, &mut h);
                u.run(&h, &mut y);
                if b > 4 { peak = y.iter().fold(peak, |a, v| a.max(v.abs())); }
            }
            peak
        };
        assert!((tone(0.02) - 1.).abs() < 0.01 && (tone(0.18) - 1.).abs() < 0.02, "{} {}", tone(0.02), tone(0.18));
        assert!(tone(0.33) < 0.01 && tone(0.45) < 0.01, "{} {}", tone(0.33), tone(0.45));
        (d, u) = (Down::default(), Up::default());
        let _ = (&mut d, &mut u);
    }
}
