//! The instrument that speaks: something that swings or knocks, a mouth with hollows that move, narrow places that hiss, and
//! a body all of it rings in. One of these is one voice. It takes a `say::Score` and a `Throat`, and nothing here allocates.

use crate::dsp::*;
use crate::say::{Score, Seg};
use crate::throat::Throat;
use gem_matter::ring::Timbre;
use std::f32::consts::{PI, TAU};

/// One hollow, by the two samples it remembers. At 0 Hz it is as loud as what goes in.
#[derive(Clone, Copy, Default)]
struct Hollow { a: f32, b: f32, c: f32, y: f32, z: f32 }
impl Hollow {
    fn set(&mut self, f: f32, wide: f32, sr: f32) {
        let r = exp2(-PI * wide / sr * std::f32::consts::LOG2_E);
        self.c = -r * r;
        self.b = 2. * r * (TAU * f / sr).cos();
        self.a = 1. - self.b - self.c;
    }
    fn run(&mut self, b: &mut Buf) { for x in b { let y = self.a * *x + self.b * self.y + self.c * self.z + 1e-20; (self.z, self.y) = (self.y, y); *x = y; } }
    /// The same the other way about: it takes out what the other puts in.
    fn undo(&mut self, b: &mut Buf) { let k = 1. / self.a.max(1e-6); for x in b { let y = k * (*x - self.b * self.y - self.c * self.z); (self.z, self.y) = (self.y, *x); *x = y; } }
}

/// Of a man: where the hollows above the third lie, and how wide.
const HIGH: [(f32, f32); 7] = [(3350., 200.), (4250., 260.), (5150., 340.), (6050., 430.), (7000., 540.), (8000., 680.), (9100., 850.)];
const MODES: usize = 5;
const BITS: usize = 5;

/// A bit of ether: it hangs on one of the voice's own overtones for a moment.
#[derive(Clone, Copy, Default)]
struct Bit { p: f32, over: f32, t: f32, long: f32, amp: f32 }

#[derive(Clone)]
pub struct Tract {
    sr: f32, dice: Dice, pub at: f32, seg: usize, note: usize,
    /// How far through its swing it is, how loud this one is, how much longer than the last, and which of a pair.
    phase: f32, swing: f32, off: f32, odd: bool, hz: f32, tilt: [f32; 2], thump: f32,
    voice: f32, air: f32, rub: f32, nose: f32, puff: f32, hiss: crate::say::Hiss, drift: f32, slow: [f32; 3],
    mouth: [Hollow; 3], high: [Hollow; 7], used: usize, pole: Hollow, zero: Hollow, narrow: [Svf; 3], modes: [Svf; MODES], gains: [f32; MODES], floor: Svf, under: Svf,
    echo: [f32; 256], put: usize, dull: f32, bright: f32, edge: f32,
    bits: [Bit; BITS], bells: [(f32, f32, f32); 3], drop: (f32, f32, f32), next_drop: f32, last: usize, loud: f32,
}
impl Tract {
    pub fn new(sr: f32) -> Tract {
        Tract { sr, dice: Dice::new(1), at: 0., seg: 0, note: 0, phase: 0., swing: 1., off: 1., odd: false, hz: 100., tilt: [0.; 2], thump: 0., voice: 0., air: 0., rub: 0., nose: 0., puff: 0., hiss: crate::say::Hiss { at: [2000.; 3], wide: [1000.; 3], amp: [0.; 3], low: 1000. }, drift: 0., slow: [0.; 3],
            mouth: Default::default(), high: Default::default(), used: 0, pole: Hollow::default(), zero: Hollow::default(), narrow: Default::default(), modes: Default::default(), gains: [0.; MODES], floor: Svf::default(), under: Svf::default(), echo: [0.; 256], put: 0, dull: 0., bright: 0., edge: 0., bits: Default::default(), bells: Default::default(), drop: (0., 0., 0.), next_drop: 0.1, last: usize::MAX, loud: 0. }
    }
    /// From the beginning, or from wherever the clock already is.
    pub fn begin(&mut self, at: f32, t: &Throat, seed: u32) {
        *self = Tract::new(self.sr);
        self.at = at;
        self.dice = Dice::new(seed ^ t.seed.rotate_left(9));
        self.slow = std::array::from_fn(|_| self.dice.unit());
        self.tunes(t);
    }
    /// What does not change while it speaks: the upper hollows, and what the body rings at.
    fn tunes(&mut self, t: &Throat) {
        self.used = 0;
        for (h, (f, w)) in self.high.iter_mut().zip(HIGH) { let f = f * t.mouth; if f < self.sr * 0.42 { h.set(f, w * t.damps.sqrt(), self.sr); self.used += 1; } }
        let r = t.of.ring();
        let steps: [f32; MODES] = match r.timbre { Timbre::Iron => [1., 2.756, 5.404, 8.933, 13.34], Timbre::Bell => [1., 2., 2.4, 3., 4.5], Timbre::Glass | Timbre::Crystal => [1., 2.32, 4.25, 6.63, 9.38], _ => [1., 1.59, 2.9, 4.6, 8.4] };
        for i in 0..MODES {
            let f = r.pitch / t.size.max(0.2) * steps[i] * (1. + 0.05 * self.dice.bi());
            let d = (r.decay / (1. + 0.6 * i as f32)).clamp(0.02, 0.35);
            // Between these two lies what makes one word another.
            let clear = if f > 900. && f < 4200. { 0.22 } else { 1. };
            self.gains[i] = if f < self.sr * 0.4 { clear / (1. + 0.45 * i as f32) } else { 0. };
            // Wide enough that an overtone always falls into it: a narrow one would wait between two of them and never ring.
            self.modes[i].set(f, (f * d / 2.2).clamp(1.5, 9.), self.sr);
        }
        self.bright = (r.hard - 0.3) * 1.5;
        self.floor.set(t.floor, 0.7, self.sr);
        self.pole.set(270., 90., self.sr);
    }
    /// Whether there is anything left to hear of it.
    pub fn done(&self, s: &Score) -> bool { self.at > s.long + 0.45 }

    /// The next block. While `at` is before 0 it is on its way and there is nothing.
    pub fn run(&mut self, s: &Score, t: &Throat, out: &mut Buf) {
        *out = [0.; BLOCK];
        let dt = BLOCK as f32 / self.sr;
        if self.at < 0. || s.n == 0 { self.at += dt; return; }
        while self.seg + 1 < s.n && s.segs[self.seg + 1].at <= self.at { self.seg += 1; }
        let over = self.at > s.long;
        let g: Seg = s.segs[self.seg];
        // Slow things: how it wanders, and what is to come of voice, breath and noise.
        for (p, f) in self.slow.iter_mut().zip([12.7, 7.1, 4.7]) { *p = wrap(*p + f * dt); }
        let flutter = (sine(self.slow[0]) + sine(self.slow[1]) + sine(self.slow[2])) * 0.0035;
        self.drift += self.dice.bi() * 0.05 - self.drift * 0.02;
        let shake = t.shakes * sine(wrap(self.at * 5.7 + self.slow[2] * 0.1));
        let mut tone = s.tone(self.at, &mut self.note);
        // What closes the mouth takes a little of the pressure from under the voice.
        if g.leant == 0. && (g.rub > 0. || g.voice < 0.3) { tone -= 0.5; }
        let hz = t.pitch * exp2((tone + 0.25 * self.drift + 0.9 * shake) / 12.) * (1. + flutter);
        self.hz = hz.clamp(18., self.sr * 0.2);
        let to = |want: f32| if over { 0. } else { want };
        let was = (self.voice, self.air, self.rub);
        let step = |v: &mut f32, want: f32, up: f32, down: f32| { let k = if want > *v { up } else { down }; *v += (want - *v) * (1. - fall(k, dt)); };
        let push = 0.62 + 0.76 * t.push;
        step(&mut self.voice, to(g.voice) * push * (1. + 0.28 * shake), 0.035, 0.045);
        // A whisper of breath goes with every vowel of whoever breathes.
        step(&mut self.air, to(g.air * (0.55 + 0.45 * t.breath.min(1.)) + g.voice * t.breath * 0.05), 0.02, 0.03);
        step(&mut self.rub, to(g.rub) * (0.75 + 0.5 * t.push), if g.sudden { 0.002 } else { 0.045 }, if g.sudden { 0.006 } else { 0.03 });
        step(&mut self.nose, to(g.nose), 0.05, 0.06);
        // The mouth.
        let mut f = s.mouth(self.seg, self.at);
        f[0] *= 1. + 0.10 * (t.push - 0.5);
        let m = t.mouth;
        let wide = [(62. + 0.05 * f[0]) * t.damps, (84. + 0.02 * f[1]) * t.damps, (125. + 0.02 * f[2]) * t.damps];
        // Under a high voice a low hollow would fall between two of its overtones.
        let first = (f[0] * m).max(self.hz * 0.95);
        let nasal = self.nose;
        // With the mouth shut and the nose open little is left of what is high, and it is back all at once.
        let shut = if g.nose > 0.9 { if g.mark == b'm' { 110. } else { 230. } } else { 0. };
        self.mouth[0].set(first, wide[0] + 70. * nasal + if g.air > 0.3 { 160. } else { 0. }, self.sr);
        self.mouth[1].set((f[1] * m).max(first + 120.), wide[1] + 90. * nasal + shut, self.sr);
        self.mouth[2].set((f[2] * m).max(f[1] * m + 150.).min(self.sr * 0.42), wide[2] + 90. * nasal + shut, self.sr);
        self.zero.set(270. + 210. * nasal, 90. + 20. * nasal, self.sr);
        if g.rub > 0. {
            let k = if g.sudden { 1. } else { 1. - fall(0.03, dt) };
            self.hiss.low += (g.hiss.low - self.hiss.low) * k;
            self.under.set(self.hiss.low * (0.6 + 0.4 * m), 0.8, self.sr);
            for i in 0..3 {
                // What is let go at the back of the mouth lies where the next vowel is.
                let at = if matches!(g.mark, b'k' | b'g') { let next = s.segs.get(self.seg + 1).filter(|_| self.seg + 1 < s.n).map_or(g.f, |n| n.f); [next[1] * 1.06 + 60., 3900., 6500.][i] } else { g.hiss.at[i] };
                self.hiss.at[i] += (at * (0.6 + 0.4 * m) - self.hiss.at[i]) * k;
                self.hiss.wide[i] += (g.hiss.wide[i] - self.hiss.wide[i]) * k;
                self.hiss.amp[i] += (g.hiss.amp[i] - self.hiss.amp[i]) * k;
                self.narrow[i].set(self.hiss.at[i], self.hiss.at[i] / self.hiss.wide[i], self.sr);
            }
        }
        // What swings, sample by sample: the way in is slow and the way back is sudden, and that is what is heard.
        let open = (0.66 - 0.16 * t.push + 0.14 * t.breath - 0.2 * t.knock).clamp(0.25, 0.85);
        let corner = (2200. + 7000. * t.push * t.push + 2600. * t.knock).min(self.sr * 0.4);
        let round = pole(corner, self.sr);
        let dp = self.hz / self.sr;
        let falls = fall(0.006, 1. / self.sr);
        let mut rubs = [0.; BLOCK];
        for i in 0..BLOCK {
            let k = (i + 1) as f32 / BLOCK as f32;
            let (v, a, r) = (was.0 + (self.voice - was.0) * k, was.1 + (self.air - was.1) * k, was.2 + (self.rub - was.2) * k);
            self.phase += dp * self.off;
            if self.phase >= 1. {
                self.phase -= 1.;
                self.odd = !self.odd;
                self.off = 1. + self.dice.bi() * (0.006 + 0.03 * t.rough + 0.035 * t.knock);
                self.swing = (1. + self.dice.bi() * (0.05 + 0.22 * t.knock)) * if self.odd { 1. - 0.55 * t.rough } else { 1. };
                // With holes in it, it does not always get as far as a sound.
                if self.dice.chance(t.holes * 0.22) { self.swing *= 0.25; }
                self.thump = 1.;
            }
            let x = self.phase / open;
            let w = dp / open;
            let mut y = if x < 1. { 2. * x - 3. * x * x } else { 0. };
            // The corner where it falls shut, rounded so that it does not whistle.
            if x < 1. && x > 1. - w { let q = (x - 1.) / w; y += 0.5 * (q + 1.) * (q + 1.); } else if (1. ..1. + w).contains(&x) { let q = (x - 1.) / w; y -= 0.5 * (1. - q) * (1. - q); }
            y *= self.swing;
            let white = self.dice.bi();
            self.thump *= falls;
            // Bone on bone: a spark of noise at each knock.
            y += t.knock * 1.3 * white * self.thump * self.thump * self.swing;
            self.tilt[0] += (y - self.tilt[0]) * round;
            // Breath is brighter than plain noise: it is made at an edge.
            let blow = white - 0.75 * self.puff;
            self.puff = white;
            let gust = if x < 1. { 0.45 + 1.1 * x * (1. - x) * 4. * 0.6 } else { 0.45 };
            let blown = if v > 0.05 { gust } else { 1. };
            out[i] = self.tilt[0] * v + blow * a * AIR * blown;
            rubs[i] = self.dice.bi() * r * if v > 0.05 { 0.35 + gust } else { 1. };
        }
        self.pole.run(out);
        self.zero.undo(out);
        for h in &mut self.mouth { h.run(out); }
        for h in &mut self.high[..self.used] { h.run(out); }
        if self.rub > 1e-4 { self.under.run(Pass::High, &mut rubs); for i in 0..3 { let (n, a) = (&mut self.narrow[i], self.hiss.amp[i]); for (o, r) in out.iter_mut().zip(&rubs) { *o += n.band(*r) * a * RUB; } } }
        for o in out.iter_mut() { *o *= VOICE; }
        self.body(t, &g, out);
        self.ether(t, &g, out);
        for o in out.iter_mut() { let x = *o; *o = if x.abs() > 0.6 { let q = x.abs() - 0.6; x.signum() * (0.6 + q / (1. + q * 2.6)) } else { x }; }
        self.at += dt;
    }

    /// Everything the voice goes through on its way out: the chest and the head it rings in, water, and what is worn before the mouth.
    fn body(&mut self, t: &Throat, _: &Seg, out: &mut Buf) {
        if t.rings > 0.01 {
            let dry = *out;
            for (m, g) in self.modes.iter_mut().zip(self.gains) { if g > 0. { for (o, x) in out.iter_mut().zip(&dry) { *o += m.band(*x) * g * t.rings * 3.; } } }
        }
        // What is hard throws back what is high and what is soft swallows it. The words lie under that.
        let over = pole(4600., self.sr);
        for o in out.iter_mut() { self.edge += (*o - self.edge) * over; *o += (*o - self.edge) * self.bright; }
        if t.floor > 60. { self.floor.run(Pass::High, out); }
        if t.wet > 0.01 {
            let dt = 1. / self.sr;
            self.next_drop -= BLOCK as f32 * dt;
            if self.next_drop <= 0. { self.next_drop = 0.02 + 0.09 * self.dice.unit() / t.wet; self.drop = (0., 260. + 520. * self.dice.unit(), 1.); }
            let (f, by) = (self.drop.1 * (1. + 1.1 * (1. - self.drop.2)), fall(0.09, dt));
            for o in out.iter_mut() { self.drop.0 = wrap(self.drop.0 + f * dt); self.drop.2 *= by; self.loud += (o.abs() - self.loud) * 0.002; *o = *o * (1. - 0.55 * t.wet * self.drop.2) + sine(self.drop.0) * self.drop.2 * self.loud * 1.3 * t.wet; }
        }
        if t.mask > 0.01 {
            let far = ((0.0011 * self.sr) as usize).min(255);
            let round = pole(5200. - 2600. * t.mask, self.sr);
            for o in out.iter_mut() {
                let back = self.echo[(self.put + 256 - far) & 255];
                let x = *o + back * 0.42 * t.mask;
                self.echo[self.put] = x;
                self.put = (self.put + 1) & 255;
                self.dull += (x - self.dull) * round;
                *o = x + (self.dull - x) * 0.55 * t.mask;
            }
        }
    }

    /// Ether sings along: bits of glass on the voice's own overtones, never where the words are, and a last ring after what is leant on.
    fn ether(&mut self, t: &Throat, g: &Seg, out: &mut Buf) {
        if t.ether <= 0.01 { return; }
        let dt = 1. / self.sr;
        let loud = self.voice.min(1.2) * t.ether;
        if self.last != self.seg {
            self.last = self.seg;
            if g.leant > 0.9 { for (i, b) in self.bells.iter_mut().enumerate() { let k = ((4300. + 1500. * i as f32) * t.mouth.min(1.2) / self.hz).round() + i as f32 * 0.003; *b = (self.dice.unit(), k * self.hz, 0.020 * t.ether * (1. - 0.25 * i as f32)); } }
        }
        let by = fall(0.55, dt);
        for b in &mut self.bells { if b.2 > 1e-5 && b.1 < self.sr * 0.42 { let step = b.1 * dt; for o in out.iter_mut() { b.0 = wrap(b.0 + step); b.2 *= by; *o += sine(b.0) * b.2; } } }
        for i in 0..BITS {
            if self.bits[i].t >= self.bits[i].long {
                if loud < 0.01 { continue; }
                // Over the words, and a low one under them.
                let f = if i == 0 { 2. * self.hz } else { (4000. + 1100. * i as f32) * (0.85 + 0.3 * self.dice.unit()) };
                let long = 0.03 + 0.08 * self.dice.unit();
                self.bits[i] = Bit { p: self.dice.unit(), over: (f / self.hz).round().max(1.), t: -0.05 * self.dice.unit(), long, amp: self.dice.unit() * if i == 0 { 0.030 } else { 0.020 } };
            }
            let b = &mut self.bits[i];
            let step = b.over * self.hz * dt;
            if step > 0.42 { b.t = b.long; continue; }
            for o in out.iter_mut() {
                b.t += dt;
                if b.t <= 0. || b.t >= b.long { continue; }
                b.p = wrap(b.p + step);
                let u = b.t / b.long;
                *o += sine(b.p) * b.amp * loud * 4. * u * (1. - u);
            }
        }
    }
}
/// How loud what swings and what hisses come out, so that talk lies where the rest of the game expects it.
const VOICE: f32 = 0.29;
const AIR: f32 = 4.;
const RUB: f32 = 2.0;
