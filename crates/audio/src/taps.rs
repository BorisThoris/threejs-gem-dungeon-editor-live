//! The first few echoes: what the nearest faces give back, one by one, before the rest has run together into a tail. They say how
//! large a place is sooner than the tail does. Six places to read from in one line of the past.

use crate::dsp::*;

const LINE: usize = 1 << 14;
/// One echo as it is heard: samples behind, how much, on which side, and the corner its face damps it above.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tap { pub late: f32, pub gain: f32, pub pan: f32, pub cut: f32 }
pub const TAPS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Now { late: f32, l: f32, r: f32, lp: f32 }
pub struct Taps { sr: f32, buf: Vec<f32>, w: usize, now: [Now; TAPS] }
impl Taps {
    pub fn new(sr: f32) -> Taps { Taps { sr, buf: vec![0.; LINE], w: 0, now: [Now::default(); TAPS] } }
    /// Adds what `send` left behind to `l` and `r`. `late` of each is in seconds.
    pub fn run(&mut self, send: &Buf, to: &[Tap; TAPS], l: &mut Buf, r: &mut Buf, gain: f32) {
        for (i, x) in send.iter().enumerate() { self.buf[(self.w + i) & (LINE - 1)] = *x; }
        let k = 1. - fall(0.4, BLOCK as f32 / self.sr);
        for (n, t) in self.now.iter_mut().zip(to) {
            let (a, b) = crate::voice::sides(t.pan);
            let (gl, gr) = (t.gain * a * gain, t.gain * b * gain);
            if gl + gr < 1e-5 && n.l + n.r < 1e-5 { continue; }
            let want = (t.late * self.sr).clamp(1., (LINE - 2 * BLOCK) as f32);
            // Another face altogether: it goes out where it was and comes in where it is. Else it slides, as one walks.
            let far = (want - n.late).abs() > 0.012 * self.sr;
            if far && n.l + n.r < 1e-4 { n.late = want; }
            let (tl, tr) = if far && n.late != want { (0., 0.) } else { (gl, gr) };
            let was = *n;
            n.l += (tl - n.l) * k;
            n.r += (tr - n.r) * k;
            if tl + tr == 0. && n.l + n.r < 1e-4 { (n.l, n.r) = (0., 0.); }
            if !far { n.late += (want - n.late) * k; }
            let (c, step) = (pole(if t.cut > 0. { t.cut } else { 4000. }, self.sr), 1. / BLOCK as f32);
            // Whoever stands still hears it from one place, in one piece. Else it is read a shade further on at every sample.
            let still = (n.late - was.late).abs() < 0.01;
            if still { n.late = was.late; }
            let mut old = [0.; BLOCK + 1];
            let first = (self.w + LINE - was.late as usize - 1) & (LINE - 1);
            if still && first + BLOCK < LINE { old.copy_from_slice(&self.buf[first..=first + BLOCK]); }
            let part = was.late - was.late as usize as f32;
            for i in 0..BLOCK {
                let u = i as f32 * step;
                let y = if still && first + BLOCK < LINE { old[i + 1] * (1. - part) + old[i] * part } else {
                    let d = was.late + (n.late - was.late) * u;
                    let whole = d as usize;
                    let (at, part) = (self.w + i + LINE - whole, d - whole as f32);
                    self.buf[at & (LINE - 1)] * (1. - part) + self.buf[(at - 1) & (LINE - 1)] * part
                };
                n.lp += (y + 1e-18 - n.lp) * c;
                l[i] += n.lp * (was.l + (n.l - was.l) * u);
                r[i] += n.lp * (was.r + (n.r - was.r) * u);
            }
        }
        self.w = (self.w + BLOCK) & (LINE - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_echo_comes_when_its_face_says() {
        let sr = 24000.;
        let mut t = Taps::new(sr);
        let mut to = [Tap::default(); TAPS];
        to[0] = Tap { late: 0.05, gain: 0.5, pan: 0.8, cut: 9000. };
        let mut out = (vec![], vec![]);
        for b in 0..400 {
            let mut x = [0.; BLOCK];
            if b == 300 { x[0] = 1.; }
            let (mut l, mut r) = ([0.; BLOCK], [0.; BLOCK]);
            t.run(&x, &to, &mut l, &mut r, 1.);
            if b >= 300 { out.0.extend(l); out.1.extend(r); }
        }
        let top = (0..out.1.len()).max_by(|a, b| out.1[*a].abs().total_cmp(&out.1[*b].abs())).unwrap();
        assert!((top as f32 / sr - 0.05).abs() < 0.001, "{top}");
        assert!(out.1[top] > 2. * out.0[top].abs() && out.1[top] < 0.5);
    }
}
