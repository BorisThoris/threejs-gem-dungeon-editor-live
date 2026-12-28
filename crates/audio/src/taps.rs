//! The first few echoes: what the nearest faces give back, one by one, before the rest has run together into a tail. They say how
//! large a place is sooner than the tail does. Six places to read from in one line of the past: one such line for what sounds all
//! along, by the faces round the ears, and a few (`Nooks`) for single noises, each by the faces round the place it was made in.

use crate::dsp::*;
use crate::rate::Down;
use crate::voice::{Bus, LINES};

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
    /// Forgets all that was said, and is at once where `to` has it: for a noise after a silence.
    fn begin(&mut self, to: &[Tap; TAPS], gain: f32) {
        self.buf.fill(0.);
        for (n, t) in self.now.iter_mut().zip(to) {
            let (a, b) = crate::voice::sides(t.pan);
            *n = Now { late: (t.late * self.sr).clamp(1., (LINE - 2 * BLOCK) as f32), l: t.gain * a * gain, r: t.gain * b * gain, lp: 0. };
        }
    }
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

/// Lines for noises that come and go. The last three belong to what meets, to whoever cries and to whoever speaks.
const SHOTS: usize = LINES - 3;
pub const MEETS: u8 = LINES as u8 - 2;
pub const CRIES: u8 = LINES as u8 - 1;
pub const SPEAKS: u8 = LINES as u8;
/// Two noises whose faces are as far off as each other, to so many seconds, are in one place.
const SAME: f32 = 0.0015;
/// How strong an echo is against what it is an echo of. All that faces give back at once would stand before the noise itself.
const STRONG: f32 = 0.5;

struct Nook { taps: Taps, to: [Tap; TAPS], full: [f32; 2 * BLOCK], down: Down, /// Seconds until the last of it has come back.
    left: f32, /// Something came in at the full rate in this pair of blocks.
    fed: bool }
/// A few places at once in which something has just been heard. Each is worked out only while there is something in it.
pub struct Nooks { of: [Nook; LINES], sr: f32 }
impl Nooks {
    pub fn new(sr: f32) -> Nooks { Nooks { of: std::array::from_fn(|_| Nook { taps: Taps::new(sr), to: Default::default(), full: [0.; 2 * BLOCK], down: Down::default(), left: 0., fed: false }), sr } }
    /// Whether nothing sounds in a line.
    pub fn over(&self, line: u8) -> bool { (line as usize).checked_sub(1).and_then(|k| self.of.get(k)).is_none_or(|n| n.left <= 0.) }
    /// How many are being worked out.
    pub fn busy(&self) -> usize { self.of.iter().filter(|n| n.left > 0.).count() }
    /// A line for a noise that begins in `late` seconds: the one of that very place, or one that is over, or the one that is over soonest.
    pub fn shot(&mut self, to: &[Tap; TAPS], late: f32) -> u8 {
        let same = |n: &Nook| n.left > 0. && n.to.iter().zip(to).all(|(a, b)| (a.gain == 0.) == (b.gain == 0.) && (a.late - b.late).abs() < SAME);
        let shots = &self.of[..SHOTS];
        let k = shots.iter().position(same).unwrap_or_else(|| (0..SHOTS).min_by(|a, b| shots[*a].left.total_cmp(&shots[*b].left)).unwrap_or(0));
        self.set(k as u8 + 1, to, late);
        k as u8 + 1
    }
    /// The faces round that line are these now. One in which something still sounds goes over to them bit by bit.
    pub fn set(&mut self, line: u8, to: &[Tap; TAPS], late: f32) {
        let Some(n) = (line as usize).checked_sub(1).and_then(|k| self.of.get_mut(k)) else { return };
        let finite = |t: &Tap| t.late.is_finite() && t.gain.is_finite() && t.pan.is_finite() && t.cut.is_finite();
        n.to = to.map(|t| if finite(&t) { Tap { gain: t.gain.clamp(0., 1.), ..t } } else { Tap::default() });
        n.wakes();
        n.left = n.left.max(if late.is_finite() { late.clamp(0., 1.) } else { 0. } + n.tail());
    }
    /// Half a pair of blocks at the full rate, the second of them if `odd`.
    pub fn feed(&mut self, bus: &Bus, odd: bool) {
        let o = odd as usize * BLOCK;
        for (n, b) in self.of.iter_mut().zip(&bus.near) {
            let any = b.iter().any(|x| *x != 0.);
            if any { n.wakes(); n.fed = true; }
            if n.left > 0. { n.full[o..o + BLOCK].copy_from_slice(b); }
        }
    }
    /// The pair is whole: what comes back of it, and of what `low` has at half the rate, goes into `low`.
    pub fn run(&mut self, low: &mut Bus) {
        for k in 0..LINES {
            let n = &mut self.of[k];
            if low.near[k].iter().any(|x| *x != 0.) { n.wakes(); }
            if n.left <= 0. { continue; }
            let mut b = [0.; BLOCK];
            n.down.run(&n.full, &mut b);
            for (b, x) in b.iter_mut().zip(&low.near[k]) { *b += x; }
            n.left -= BLOCK as f32 / self.sr;
            if n.fed || b.iter().any(|x| x.abs() > 1e-6) { n.left = n.left.max(n.tail()); }
            n.fed = false;
            let Nook { taps, to, .. } = n;
            taps.run(&b, to, &mut low.l, &mut low.r, STRONG);
        }
    }
}
impl Nook {
    /// Something is heard in it after a silence.
    fn wakes(&mut self) {
        if self.left > 0. { return; }
        self.taps.begin(&self.to, STRONG);
        (self.down, self.full, self.left) = (Down::default(), [0.; 2 * BLOCK], self.tail());
    }
    /// Until the farthest face has answered, and a line that was taken over has let go of the last one.
    fn tail(&self) -> f32 { self.to.iter().fold(0f32, |a, t| a.max(t.late)) + 0.2 }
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
