//! Reverberation: eight delay lines feeding each other through a Householder mirror. One of these is the room you are
//! standing in and changes with it; another is the hall the music was recorded in and does not.

use crate::dsp::*;

const LINES: usize = 8;
const MASK: usize = 8191;
/// Lines sit a little more than a power of two apart, or all eight would fight over the same corner of the cache.
const STRIDE: usize = MASK + 1 + 272;
/// Milliseconds, mutually awkward so no two echoes agree.
const MS: [f32; LINES] = [21.7, 27.1, 32.9, 38.3, 44.9, 50.3, 58.7, 67.1];

pub struct Hall {
    sr: f32, buf: Vec<f32>, w: usize, len: [f32; LINES], keep: [f32; LINES], lp: [f32; LINES], damp: f32, /// What is low goes by itself where it lasts longer or shorter than the rest: how much more of it each line keeps.
    bass: [f32; LINES], more: [f32; LINES], under: f32,
    ap: Vec<f32>, apw: [usize; 3], apl: [usize; 3], sway: f32, hp: f32, t60: f32, set: f32, /// The low cut's pole: about 90 Hz at any rate.
    cut: f32,
}
impl Hall {
    /// `scale` stretches every line: 1 is a room, 1.2 a hall. Lines hold 8192 samples, enough for that at 96 kHz.
    pub fn new(sr: f32, scale: f32) -> Self {
        let len = MS.map(|m| (m * 0.001 * scale * sr).clamp(8., MASK as f32 - 40.));
        let apl = [3.1, 5.3, 8.9].map(|m| ((m * 0.001 * sr) as usize).clamp(4, 2040));
        let mut h = Hall { sr, buf: vec![0.; LINES * STRIDE], w: 0, len, keep: [0.; LINES], lp: [0.; LINES], damp: 0.5, bass: [0.; LINES], more: [0.; LINES], under: pole(420., sr), ap: vec![0.; 3 * 2048], apw: [0; 3], apl, sway: 0., hp: 0., t60: 0., set: 0., cut: pole(92., sr) };
        h.tune(1., 4000.);
        h
    }
    /// Seconds to fall 60 dB, and where the walls start to swallow the top.
    pub fn tune(&mut self, t60: f32, damp: f32) {
        if (t60 - self.t60).abs() < 0.002 && (damp - self.set).abs() < 5. { return; }
        (self.t60, self.set) = (t60, damp);
        for i in 0..LINES { self.keep[i] = fall(t60, self.len[i] / self.sr); }
        self.damp = pole(damp, self.sr);
        self.more = [0.; LINES];
    }
    /// The same, with `low` seconds for what is under some 400 Hz.
    pub fn tune_low(&mut self, t60: f32, damp: f32, low: f32) {
        self.tune(t60, damp);
        for i in 0..LINES { self.more[i] = fall(low, self.len[i] / self.sr) - self.keep[i]; }
    }

    /// Adds the wet signal of `send` to `l` and `r`.
    pub fn run(&mut self, send: &Buf, l: &mut Buf, r: &mut Buf, gain: f32) {
        // Two lines drift by a fraction of a millisecond: without it a long tail settles into a hum.
        self.sway = wrap(self.sway + 0.31 * BLOCK as f32 / self.sr);
        let drift = [sine(self.sway), sine(wrap(self.sway + 0.4))].map(|s| s * 0.00022 * self.sr);
        // Every line is longer than a block, so a whole block can be read out before any of it is written back.
        let mut read = [[0f32; LINES]; BLOCK];
        for i in 0..LINES {
            let d = self.len[i] + if i % 4 == 1 { drift[i / 4] } else { 0. };
            let (whole, part) = (d as usize, d.fract());
            let line = &self.buf[i * STRIDE..][..MASK + 1];
            let from = self.w + MASK + 1 - whole;
            let mut old = line[(from + MASK) & MASK];
            for (n, y) in read.iter_mut().enumerate() { let v = line[(from + n) & MASK]; y[i] = v + (old - v) * part; old = v; }
        }
        let split = self.more[0] != 0.;
        for (n, y) in read.iter_mut().enumerate() {
            // Keep the rumble out of the tail, and denormals out of the loop.
            self.hp += (send[n] - self.hp) * self.cut;
            let mut x = send[n] - self.hp + 1e-18;
            for a in 0..3 {
                let at = a * 2048 + self.apw[a];
                let d = self.ap[at];
                let z = d - 0.6 * x;
                self.ap[at] = x + 0.6 * z;
                self.apw[a] += 1;
                if self.apw[a] >= self.apl[a] { self.apw[a] = 0; }
                x = z;
            }
            for i in 0..LINES { self.lp[i] += (y[i] - self.lp[i]) * self.damp; y[i] = self.lp[i] * self.keep[i]; }
            if split { for i in 0..LINES { self.bass[i] += (self.lp[i] - self.bass[i]) * self.under; y[i] += self.bass[i] * self.more[i]; } }
            l[n] += (y[0] - y[3] + y[4] - y[7]) * gain;
            r[n] += (y[1] - y[2] + y[5] - y[6]) * gain;
            let mirror = y.iter().sum::<f32>() * 0.25;
            for i in 0..LINES { y[i] += x * SIGN[i] - mirror; }
        }
        for i in 0..LINES {
            let line = &mut self.buf[i * STRIDE..][..MASK + 1];
            for (n, y) in read.iter().enumerate() { line[(self.w + n) & MASK] = y[i]; }
        }
        self.w = (self.w + BLOCK) & MASK;
    }
}
const SIGN: [f32; LINES] = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5, -0.5];

/// The score's echo, thrown from side to side on the beat.
pub struct Echo { buf: Vec<f32>, w: usize, len: usize, lp: f32, dull: f32 }
impl Echo {
    pub fn new(sr: f32, seconds: f32) -> Self { let len = (sr * seconds) as usize; Echo { buf: vec![0.; len * 2], w: 0, len, lp: 0., dull: pole(2700., sr) } }
    pub fn run(&mut self, send: &Buf, l: &mut Buf, r: &mut Buf, gain: f32) {
        for n in 0..BLOCK {
            let (a, b) = (self.buf[self.w], self.buf[if self.w < self.len { self.w + self.len } else { self.w - self.len }]);
            // Twice round the loop: the near tap is heard left, the far one right.
            self.lp += (a - self.lp) * self.dull;
            self.buf[self.w] = send[n] + self.lp * 0.32 + 1e-18;
            self.w += 1;
            if self.w >= 2 * self.len { self.w = 0; }
            l[n] += b * gain;
            r[n] += a * gain * 0.7;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rate::{Down, Up};

    /// Four seconds of a hall's answer to one click, at the full rate or by way of half of it, as the mixer does.
    fn answer(half: bool, scale: f32, t60: f32, damp: f32) -> Vec<f32> {
        let sr = 48000.;
        let mut h = Hall::new(if half { sr * 0.5 } else { sr }, scale);
        h.tune(t60, damp);
        let (mut down, mut up) = (Down::default(), [Up::default(); 2]);
        let mut out = vec![];
        for b in 0..(4. * sr) as usize / (2 * BLOCK) {
            let mut x = [0.; 2 * BLOCK];
            if b == 0 { x[0] = 1.; }
            if half {
                let (mut s, mut l, mut r) = ([0.; BLOCK], [0.; BLOCK], [0.; BLOCK]);
                down.run(&x, &mut s);
                h.run(&s, &mut l, &mut r, 1.);
                let (mut ul, mut ur) = ([0.; 2 * BLOCK], [0.; 2 * BLOCK]);
                up[0].run(&l, &mut ul);
                up[1].run(&r, &mut ur);
                out.extend(ul.iter().zip(&ur).map(|(a, b)| a + b));
            } else {
                for k in 0..2 {
                    let (mut l, mut r) = ([0.; BLOCK], [0.; BLOCK]);
                    h.run(x[k * BLOCK..][..BLOCK].try_into().unwrap(), &mut l, &mut r, 1.);
                    out.extend(l.iter().zip(&r).map(|(a, b)| a + b));
                }
            }
        }
        out
    }
    /// Seconds to fall 60 dB, from the Schroeder curve between -5 and -25 dB.
    fn t60(x: &[f32]) -> f32 {
        let mut left: Vec<f64> = x.iter().rev().scan(0f64, |a, v| { *a += (*v as f64).powi(2); Some(*a) }).collect();
        left.reverse();
        let db = |i: usize| 10. * (left[i] / left[0]).log10();
        let (a, b) = ((0..x.len()).find(|i| db(*i) < -5.).unwrap(), (0..x.len()).find(|i| db(*i) < -25.).unwrap());
        (b - a) as f32 / 48000. * 3.
    }
    /// Energy of the tail in a band, in dB.
    fn band(x: &[f32], f: f32) -> f32 {
        let mut s = crate::dsp::Svf::default();
        s.set(f, 1.4, 48000.);
        10. * x[2400..].iter().map(|v| { let y = s.band(*v); (y * y) as f64 }).sum::<f64>().log10() as f32
    }

    /// Boards take what is low and stone does not: each of the three bands dies in its own time.
    #[test]
    fn each_band_dies_in_its_own_time() {
        for want in [[0.5f32, 0.7, 0.7], [2.4, 1.9, 1.3], [1.4, 0.45, 0.25], [3.2, 2.8, 1.8]] {
            let sr = 24000.;
            let mut h = Hall::new(sr, 1.);
            let r = crate::answers::tuned(&crate::answers::Answer { dies: want.map(|t| -3.5 * (1. - t / 3.5).ln()), much: 1., ..Default::default() });
            h.tune_low(r.t60, r.damp, r.low);
            let mut out = vec![];
            for b in 0..(5. * sr) as usize / BLOCK { let mut x = [0.; BLOCK]; if b == 0 { x[0] = 1.; } let (mut l, mut q) = ([0.; BLOCK], [0.; BLOCK]); h.run(&x, &mut l, &mut q, 1.); out.extend(l); }
            let dies = |f: f32| { let mut s = [crate::dsp::Svf::default(); 2]; for s in &mut s { s.set(f, 1.4, sr); } let y: Vec<f32> = out.iter().map(|v| { let a = s[0].band(*v); s[1].band(a) }).collect(); t60(&y) * 2. };
            let got = [dies(200.), dies(1000.), dies(4000.)];
            eprintln!("wanted {want:?}, got {got:?}");
            for (g, w) in got.iter().zip(want) { assert!((g / w - 1.).abs() < 0.3, "{got:?} for {want:?}"); }
        }
    }

    #[test]
    fn at_half_the_rate_the_halls_are_the_same_halls() {
        // The music's hall, and the smallest and the largest room.
        for (scale, t, damp) in [(1.18, 3.1, 5200.), (1., 0.4, 2600.), (1., 3.3, 4600.)] {
            let (full, half) = (answer(false, scale, t, damp), answer(true, scale, t, damp));
            let (a, b) = (t60(&full), t60(&half));
            eprintln!("hall {scale} {t} {damp}: decay {a:.2} s at the full rate, {b:.2} s at half");
            assert!((a / b - 1.).abs() < 0.08, "{a} {b}");
            for f in [125., 250., 500., 1000., 2000., 4000., 8000.] {
                let (x, y) = (band(&full, f), band(&half, f));
                eprintln!("    {f:>5} Hz: {x:.1} dB, {y:.1} dB");
                assert!((x - y).abs() < if f < 6000. { 1.5 } else { 3. }, "{f} Hz: {x} {y}");
            }
        }
    }
}
