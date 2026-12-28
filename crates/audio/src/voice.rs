//! One voice: a source, a pitch envelope, a filter, dirt, an amplitude envelope and a place in the stereo field.
//! Every one-shot is a few of these stacked; every note of the score is one or two. A `Tone` is the recipe, a `Voice`
//! is the recipe being played, and a `Pool` is a fixed set of them that never allocates and never clicks.

use crate::shower::Shower;
use crate::dsp::*;

/// Strikeable things, as the frequencies they ring at. Ratio, loudness, length relative to the first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Body { Bell, Crystal, Glass, Wood, Stone, Iron, Bone, Skin }
const PARTS: usize = 8;
type Partial = (f32, f32, f32);
impl Body {
    /// The highest partial it has.
    fn top(self) -> f32 { self.parts().iter().fold(0., |a, p| if p.1 > 0. { a.max(p.0) } else { a }) }
    fn parts(self) -> [Partial; PARTS] {
        const O: Partial = (0., 0., 1.);
        match self {
            // A hum an octave down and a minor third in the middle: what makes a church bell sound like bad news.
            Body::Bell => [(0.5, 0.5, 1.3), (1., 1., 1.), (1.19, 0.65, 0.7), (1.5, 0.35, 0.5), (2., 0.7, 0.45), (2.52, 0.3, 0.25), (3.01, 0.25, 0.2), (4.1, 0.2, 0.12)],
            // Nearly harmonic, with twins a hair apart so it shimmers instead of ringing.
            Body::Crystal => [(1., 1., 1.), (1.003, 0.6, 1.1), (2.001, 0.55, 0.75), (3.006, 0.36, 0.55), (4.02, 0.28, 0.42), (5.04, 0.2, 0.32), (6.9, 0.14, 0.22), (9.2, 0.1, 0.15)],
            Body::Glass => [(1., 1., 1.), (2.32, 0.7, 0.7), (4.25, 0.5, 0.45), (6.63, 0.35, 0.3), (9.38, 0.2, 0.2), O, O, O],
            Body::Wood => [(1., 1., 1.), (2.57, 0.45, 0.55), (4.1, 0.25, 0.35), (5.63, 0.16, 0.25), (7.2, 0.08, 0.2), O, O, O],
            Body::Stone => [(1., 1., 1.), (1.47, 0.7, 0.8), (2.09, 0.55, 0.6), (2.92, 0.4, 0.45), (4.3, 0.25, 0.3), (6.1, 0.15, 0.2), O, O],
            Body::Iron => [(1., 0.8, 1.), (1.593, 1., 0.9), (2.135, 0.7, 0.8), (2.83, 0.6, 0.65), (3.74, 0.5, 0.5), (4.93, 0.4, 0.38), (6.37, 0.3, 0.28), (8.1, 0.2, 0.2)],
            Body::Bone => [(1., 1., 1.), (2.76, 0.6, 0.6), (5.4, 0.35, 0.35), (7.1, 0.2, 0.25), O, O, O, O],
            Body::Skin => [(1., 1., 1.), (1.594, 0.6, 0.6), (2.136, 0.4, 0.45), (2.296, 0.3, 0.4), (2.653, 0.25, 0.35), (2.918, 0.2, 0.3), O, O],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Src {
    Sine, Tri, /// Two saws this many semitones apart.
    Saw(f32), /// Width of the high half.
    Pulse(f32), Noise,
    /// Modulator ratio, index, seconds for the index to die away.
    Fm(f32, f32, f32),
    /// A plucked string: brightness 0..1.
    Pluck(f32),
    /// A struck body: brightness 0..1 tilts the partials.
    Strike(Body, f32),
    /// Two saws through three moving formants. 0 is "oo", 1 is "ah".
    Choir(f32),
    /// Random specks per second: crumbs, embers, links of chain.
    Grit(f32),
    /// The ether: a cloud of tiny glass grains, all of them notes of one chord.
    Dust(Cloud),
    /// Fibres, grit, splinters, bubbles: many small breaks.
    Shower(Shower),
}

/// A cloud wanders from one rung to another of a ladder made of its chord, one octave every four rungs, over the length
/// of its tone, while the grains per second go from `thin` to `thick`. One voice however many grains.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cloud { pub chord: [f32; 4], pub from: f32, pub to: f32, pub thin: f32, pub thick: f32, /// Seconds each grain rings.
    pub ring: f32, /// Semitones the grains are out of tune with one another.
    pub warp: f32 }
/// A chord as the bottom octave of a ladder, from middle C.
pub fn ladder(chord: [u8; 4]) -> [f32; 4] { let mut c = chord.map(|n| 60 + n % 12); c.sort_unstable(); c.map(|n| n as f32) }
pub fn rung(chord: &[f32; 4], i: f32) -> f32 { let i = i.floor() as i32; chord[i.rem_euclid(4) as usize] + 12. * i.div_euclid(4) as f32 }

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub src: Src,
    /// Start and end pitch in Hz (`to` 0 stays put), and the seconds the slide mostly takes.
    pub f: f32, pub to: f32, pub slide: f32,
    /// Attack, hold and time to fall by 60 dB.
    pub a: f32, pub h: f32, pub d: f32,
    pub amp: f32,
    /// Filter: kind, start and end cutoff, seconds between them, resonance.
    pub pass: Option<Pass>, pub c: f32, pub cto: f32, pub ct: f32, pub q: f32,
    pub drive: f32, /// Sample-and-hold rate in Hz and a coarse staircase with it: the pixel in the sound.
    pub crush: f32,
    pub at: f32, pub pan: f32, pub send: f32,
    /// Vibrato: Hz and semitones.
    pub vib: (f32, f32),
    /// For what is struck: seconds the two are against each other, 0 for a tap that is over at once, and how many times it swings by
    /// itself (`Ring::own`), 0 for as long as `d` says.
    pub tap: f32, pub own: f32,
    /// How far pitch and timing may wander from one playing to the next.
    pub loose: f32,
}
/// The blank recipe that patches are written against.
pub const T: Tone = Tone {
    src: Src::Sine, f: 440., to: 0., slide: 0.05, a: 0.001, h: 0., d: 0.2, amp: 0.5, pass: None, c: 1000., cto: 0., ct: 0.1, q: 0.7,
    drive: 0., crush: 0., at: 0., pan: 0., send: 1., vib: (0., 0.), tap: 0., own: 0., loose: 0.02,
};

/// Where and how loudly a tone is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub gain: f32, pub pan: f32, /// Low-pass corner in Hz: what walls leave of it.
    pub cut: f32, /// How much of the room comes with it.
    pub wet: f32, /// Seconds it is on its way.
    pub late: f32 }
pub const HERE: Place = Place { gain: 1., pan: 0., cut: 20000., wet: 0.25, late: 0. };

/// The last few samples of a mono source, round in a ring: what the far ear has not heard yet.
pub type Past = [f32; RING];
const RING: usize = 128;
const WRAP: usize = RING - 1;

/// Stereo and reverb send for one block. `head` is how many samples sound needs to get round the listener's head; 0 for
/// buses that are not in the world.
pub struct Bus { pub l: Buf, pub r: Buf, pub s: Buf, pub head: f32, /// Where in every source's ring this block goes.
    at: usize, /// Of `s`, what has faces of its own to come back from; and that by itself, line by line (`taps::Nooks`).
    pub own: Buf, pub near: [Buf; LINES] }
/// Places at once that single noises are thrown back in.
pub const LINES: usize = 9;
impl Bus {
    pub fn new(head: f32) -> Self { Bus { l: [0.; BLOCK], r: [0.; BLOCK], s: [0.; BLOCK], head: head.min(90.), at: 0, own: [0.; BLOCK], near: [[0.; BLOCK]; LINES] } }
    /// Seven tenths of a millisecond, the width of a head.
    pub fn world(sr: f32) -> Self { Bus::new(0.0007 * sr) }
    pub fn clear(&mut self) { self.l = [0.; BLOCK]; self.r = [0.; BLOCK]; self.s = [0.; BLOCK]; self.own = [0.; BLOCK]; self.near = [[0.; BLOCK]; LINES]; self.at = (self.at + BLOCK) & WRAP; }
    /// Of what has just gone to the room `sent` times over, `gain` times goes to the faces round it. No line is number 0.
    pub fn nook(&mut self, line: u8, b: &Buf, gain: f32, sent: f32) {
        let Some(near) = (line as usize).checked_sub(1).and_then(|k| self.near.get_mut(k)) else { return };
        for i in 0..BLOCK { near[i] += b[i] * gain; self.own[i] += b[i] * sent; }
    }
    /// Constant-power pan and, in the world, the far ear hears it later as well as quieter. `late` is where the
    /// delay stood after the last block, positive for a sound on the right, and slides so a turning head never clicks.
    pub fn add(&mut self, b: &Buf, past: &mut Past, late: &mut f32, gain: f32, pan: f32, send: f32) {
        let (gl, gr) = sides(pan);
        let (gl, gr) = (gain * gl, gain * gr);
        let sent = gain * send;
        for i in 0..BLOCK { self.s[i] += b[i] * sent; }
        if self.head <= 0. {
            for i in 0..BLOCK { self.l[i] += b[i] * gl; self.r[i] += b[i] * gr; }
            return;
        }
        let at = self.at;
        for i in 0..BLOCK { past[(at + i) & WRAP] = b[i]; }
        let to = pan.clamp(-1., 1.) * self.head;
        // A sound that stays put is delayed by whole samples, which is only a lookup.
        let to = if (to - *late).abs() < 0.02 || (to.round() - *late).abs() < 1e-3 { to.round() } else { to };
        let (near, far, gn, gf) = if *late > 0. || *late == 0. && to > 0. { (&mut self.r, &mut self.l, gr, gl) } else { (&mut self.l, &mut self.r, gl, gr) };
        for i in 0..BLOCK { near[i] += b[i] * gn; }
        let slide = (to - *late) / BLOCK as f32;
        if slide == 0. {
            let back = RING - late.abs() as usize;
            for i in 0..BLOCK { far[i] += past[(at + i + back) & WRAP] * gf; }
            return;
        }
        // Crossing the middle, the ears change places for a moment: near enough, at under a sample of delay.
        for i in 0..BLOCK {
            *late += slide;
            let d = late.abs();
            let (n, part) = (d as usize, d.fract());
            let j = at + i + RING - n;
            far[i] += (past[j & WRAP] * (1. - part) + past[(j - 1) & WRAP] * part) * gf;
        }
        *late = to;
    }
}
pub fn sides(pan: f32) -> (f32, f32) {
    let p = (pan.clamp(-1., 1.) + 1.) * 0.125;
    (sine(p + 0.25), sine(p))
}

const STRING: usize = 4096;

struct Voice {
    /// Played at half the rate: it has nothing up top to lose.
    slow: bool, /// Where it is thrown back: see `Bus::nook`.
    line: u8,
    on: bool, prio: u8, t: Tone, at: Place, age: f32, env: f32, /// 1 while living, ramps to 0 when stolen or released.
    life: f32, dying: f32,
    p: f32, p2: f32, hold: f32, held: f32, vp: f32,
    f1: Svf, f2: Svf, f3: Svf, wall: (f32, f32), dice: Dice,
    re: [f32; PARTS], im: [f32; PARTS], co: [f32; PARTS], si: [f32; PARTS],
    string: Vec<f32>, w: usize, last: f32, past: Past, late: f32, /// Octaves the pitch and the filter have to travel.
    slide: f32, sweep: f32,
}
impl Voice {
    fn new() -> Self {
        Voice {
            slow: false, line: 0, on: false, prio: 0, t: T, at: HERE, age: 0., env: 0., life: 1., dying: 0., p: 0., p2: 0., hold: 0., held: 0., vp: 0.,
            f1: Svf::default(), f2: Svf::default(), f3: Svf::default(), wall: (0., 0.), dice: Dice(1),
            re: [0.; PARTS], im: [0.; PARTS], co: [0.; PARTS], si: [0.; PARTS], string: vec![0.; STRING], w: 0, last: 0., past: [0.; RING], late: 0., slide: 0., sweep: 0.,
        }
    }

    fn start(&mut self, t: Tone, at: Place, prio: u8, sr: f32, dice: &mut Dice) {
        self.on = true;
        self.prio = prio;
        self.t = t;
        self.at = at;
        self.age = -t.at;
        self.env = 0.;
        self.life = 1.;
        self.dying = 0.;
        self.p = 0.;
        self.p2 = 0.37;
        self.hold = 1.;
        self.held = 0.;
        self.vp = dice.unit();
        self.wall = (0., 0.);
        self.past = [0.; RING];
        self.late = f32::NAN;
        self.slide = if t.to > 0. { (t.to / t.f).log2() } else { 0. };
        self.sweep = if t.cto > 0. { (t.cto / t.c).log2() } else { 0. };
        self.dice = Dice(dice.next() | 1);
        for f in [&mut self.f1, &mut self.f2, &mut self.f3] { f.clear(); }
        match t.src {
            Src::Strike(body, bright) => for (i, (ratio, loud, long)) in body.parts().into_iter().enumerate() {
                let f = t.f * ratio * (1. + dice.bi() * t.loose * 0.15);
                let on = loud > 0. && f < sr * 0.45;
                // By itself it goes on for so many swings; what holds it takes from every partial alike.
                let long = if t.own > 0. { 1. / (f / (t.own * 6.9) + 1. / t.d) } else { t.d * long };
                let fall = fall(long, 1. / sr);
                // What is quicker than the touch itself is not set going; and what is higher gets out of it better.
                let loud = if t.tap > 0. { loud * ratio.sqrt() / (1. + (f * t.tap * 1.25).powi(2)) } else { loud };
                let (s, c) = (f / sr * std::f32::consts::TAU).sin_cos();
                // Starting on the zero crossing: a strike with no step in it.
                self.re[i] = if on { loud * (0.25 + 0.75 * bright).powf(i as f32 * 0.6) * dice.jit(t.loose * 3.) } else { 0. };
                self.im[i] = 0.;
                self.co[i] = c * fall;
                self.si[i] = s * fall;
            },
            Src::Pluck(bright) => {
                let n = ((sr / t.f) as usize).clamp(4, STRING - 4);
                let k = pole(500. + 9000. * bright * bright, sr);
                let mut y = 0.;
                for i in 0..n { y += (self.dice.bi() - y) * k; self.string[i] = y; }
                // Plucked a fifth of the way along, and with no offset to thump.
                let nick = (n / 5).max(1);
                let mean = self.string[..n].iter().sum::<f32>() / n as f32;
                let mut top = 1e-3f32;
                for i in (0..n).rev() {
                    let x = self.string[i] - if i >= nick { self.string[i - nick] * 0.9 } else { mean };
                    self.string[i] = x;
                    top = top.max(x.abs());
                }
                for x in &mut self.string[..n] { *x /= top; }
                self.w = n;
                self.last = 0.;
            }
            Src::Dust(_) | Src::Shower(_) => { self.re = [0.; PARTS]; self.im = [0.; PARTS]; }
            _ => {}
        }
    }

    /// Loudness envelope at an age: rise, hold, then an exponential fall.
    fn level(&self, age: f32) -> f32 {
        let t = &self.t;
        if age <= 0. { return 0.; }
        if age < t.a { let x = age / t.a; return x * (2. - x); }
        // Struck and plucked things carry their own decay; the envelope only keeps the books.
        if matches!(t.src, Src::Strike(..) | Src::Pluck(_)) && t.h == 0. { return if age < t.d * 1.3 { 1. } else { (1. - (age - t.d * 1.3) * 20.).max(0.) }; }
        if age < t.a + t.h { 1. } else { fall(t.d, age - t.a - t.h) }
    }

    fn fill(&mut self, b: &mut Buf, sr: f32) {
        let (t, dt) = (self.t, 1. / sr);
        let age = self.age.max(0.);
        let bend = if t.to > 0. { t.f * exp2(self.slide * (1. - fall(t.slide * 2., age))) } else { t.f };
        let bend = if t.vib.1 != 0. {
            self.vp = wrap(self.vp + t.vib.0 * BLOCK as f32 * dt);
            bend * exp2(t.vib.1 * sine(self.vp) * (age * 2.).min(1.) / 12.)
        } else { bend };
        let dp = (bend * dt).min(0.45);
        match t.src {
            // Each sample's phase from the block's first, not from the one before: no chain, so it runs four or eight wide.
            Src::Sine => { let p = self.p; for (i, x) in b.iter_mut().enumerate() { *x = sine(wrap(p + dp * i as f32)); } self.p = wrap(p + dp * BLOCK as f32); }
            Src::Tri => { let p = self.p; for (i, x) in b.iter_mut().enumerate() { *x = 1. - 4. * (wrap(p + dp * i as f32) - 0.5).abs(); } self.p = wrap(p + dp * BLOCK as f32); }
            Src::Saw(apart) => {
                let d2 = dp * exp2(apart / 12.);
                let (p, p2) = (self.p, self.p2);
                for (i, x) in b.iter_mut().enumerate() { *x = 0.5 * (saw_at(wrap(p + dp * i as f32), dp) + saw_at(wrap(p2 + d2 * i as f32), d2)); }
                (self.p, self.p2) = (wrap(p + dp * BLOCK as f32), wrap(p2 + d2 * BLOCK as f32));
            }
            Src::Pulse(w) => for x in b { *x = 0.7 * pulse(&mut self.p, dp, w); },
            Src::Noise => for x in b { *x = self.dice.bi(); },
            Src::Fm(ratio, index, dies) => {
                let ix = index * fall(dies, age) * 0.159;
                let dm = dp * ratio;
                for x in b {
                    *x = sine(wrap(self.p + ix * sine(self.p2)));
                    self.p = wrap(self.p + dp);
                    self.p2 = wrap(self.p2 + dm);
                }
            }
            Src::Grit(rate) => {
                let odds = (rate * dt * 4294967296.) as u32;
                for x in b { *x = if self.dice.next() < odds { self.dice.bi() * 4. } else { 0. }; }
            }
            Src::Strike(..) | Src::Dust(_) | Src::Shower(_) => {
                match t.src { Src::Dust(c) => self.grain(c, age, sr), Src::Shower(s) => self.shed(s, age, sr), _ => {} }
                for x in b {
                    // Eight small rotations; kept as whole-array passes so they become vector instructions.
                    let (re, im) = (self.re, self.im);
                    for i in 0..PARTS { self.re[i] = re[i] * self.co[i] - im[i] * self.si[i]; }
                    for i in 0..PARTS { self.im[i] = re[i] * self.si[i] + im[i] * self.co[i]; }
                    let m = &self.im;
                    let y = (m[0] + m[4]) + (m[1] + m[5]) + (m[2] + m[6]) + (m[3] + m[7]);
                    *x = y * 0.45;
                }
            }
            Src::Pluck(bright) => {
                let soft = 0.55 - 0.45 * bright;
                let back = (sr / bend - soft / (1. - soft)).clamp(2., (STRING - 2) as f32);
                let (whole, part) = (back as usize, back.fract());
                let keep = fall(t.d, 1. / bend).min(0.9995);
                for x in b {
                    let i = self.w + STRING - whole;
                    let y = self.string[i % STRING] * (1. - part) + self.string[(i - 1) % STRING] * part;
                    self.last = y * (1. - soft) + self.last * soft;
                    self.string[self.w] = self.last * keep + 1e-18;
                    self.w = (self.w + 1) % STRING;
                    *x = y;
                }
            }
            Src::Choir(ah) => {
                let d2 = dp * 1.006;
                let mix = |a: f32, b: f32| a + (b - a) * ah;
                self.f1.set(mix(330., 700.), 5., sr);
                self.f2.set(mix(800., 1150.), 7., sr);
                self.f3.set(mix(2300., 2700.), 8., sr);
                let (p, p2) = (self.p, self.p2);
                for (i, x) in b.iter_mut().enumerate() { *x = saw_at(wrap(p + dp * i as f32), dp) + saw_at(wrap(p2 + d2 * i as f32), d2); }
                (self.p, self.p2) = (wrap(p + dp * BLOCK as f32), wrap(p2 + d2 * BLOCK as f32));
                // The three formants side by side in one loop: three chains the processor can run at once.
                for x in b { let y = *x; *x = self.f1.band(y) + 0.55 * self.f2.band(y) + 0.14 * self.f3.band(y); }
            }
        }
    }

    /// Perhaps strikes one more grain, in the place of the faintest: a note, an octave above its rung to keep it small,
    /// and a glassy partial that is gone sooner.
    fn grain(&mut self, c: Cloud, age: f32, sr: f32) {
        let u = (age / (self.t.a + self.t.h + self.t.d * 0.4)).min(1.);
        let rate = c.thin + (c.thick - c.thin) * u;
        if !self.dice.chance(rate * BLOCK as f32 / sr) { return; }
        let i = c.from + (c.to - c.from) * u + 1.6 * self.dice.bi();
        let f = midi(rung(&c.chord, i) + 12. + c.warp * self.dice.bi()).clamp(40., 9000.);
        let amp = (0.65 + 0.75 * self.dice.unit()) * exp2(0.4 * (900. / f).log2());
        // The thicker they fall the shorter they ring, so that none is cut off while it can be heard.
        let ring = c.ring.min(5. / rate.max(1.)) * self.dice.jit(0.3);
        self.pebble(f, amp, ring, [(1., 1., 1.), (2.32, 0.4, 0.45)], sr);
    }
    /// Strikes one pair of partials, each a pitch, a loudness and a length against the grain's.
    fn pebble(&mut self, f: f32, amp: f32, ring: f32, parts: [(f32, f32, f32); 2], sr: f32) {
        let energy = |k: usize| self.re[k] * self.re[k] + self.im[k] * self.im[k];
        let at = (0..PARTS).step_by(2).min_by(|&a, &b| energy(a).total_cmp(&energy(b))).unwrap_or(0);
        for (part, (ratio, loud, long)) in parts.into_iter().enumerate() {
            let k = at + part;
            let heard = f * ratio < sr * 0.45;
            let (fall, (s, co)) = (fall(ring * long, 1. / sr), (f * ratio / sr * std::f32::consts::TAU).sin_cos());
            (self.re[k], self.im[k], self.co[k], self.si[k]) = (if heard { amp * loud } else { 0. }, 0., co * fall, s * fall);
        }
    }

    /// The next of a shower when its time has come; `p` is how long that is.
    fn shed(&mut self, s: Shower, age: f32, sr: f32) {
        let step = BLOCK as f32 / sr;
        if s.up > 0. {
            let m = exp2(s.up * step / s.ring);
            for i in 0..PARTS {
                let (long, turn) = (self.co[i].hypot(self.si[i]), self.si[i].atan2(self.co[i]) * m);
                (self.co[i], self.si[i]) = (long * turn.cos(), long * turn.sin());
            }
        }
        self.p -= step;
        if self.p > 0. || age >= s.secs { return; }
        let (g, wait) = s.next(age / s.secs, &mut self.dice);
        self.p = (self.p + wait).max(0.);
        self.pebble(g.f * self.t.f / s.lo, g.amp, g.ring, g.parts, sr);
    }

    fn run(&mut self, bus: &mut Bus, sr: f32) {
        let step = BLOCK as f32 / sr;
        if self.age + step <= 0. { self.age += step; return; }
        let mut b = [0.; BLOCK];
        self.fill(&mut b, sr);
        let t = &self.t;
        if let Some(pass) = t.pass && !matches!(t.src, Src::Choir(_)) {
            let c = if t.cto > 0. { t.c * exp2(self.sweep * (1. - fall(t.ct * 2., self.age.max(0.)))) } else { t.c };
            self.f1.set(c, t.q, sr);
            self.f1.run(pass, &mut b);
        }
        if t.drive > 0. { let g = 1. + t.drive * 4.; for x in &mut b { *x = soft(*x * g) * (1. + 1. / g); } }
        self.age += step;
        self.life = (self.life - self.dying).max(0.);
        let env = self.level(self.age) * self.life;
        let slope = (env - self.env) / BLOCK as f32;
        let from = self.env;
        for (i, x) in b.iter_mut().enumerate() { *x *= from + slope * (i + 1) as f32; }
        self.env = env;
        if t.crush > 0. {
            let k = t.crush / sr;
            for x in &mut b {
                self.hold += k;
                if self.hold >= 1. { self.hold -= 1.; self.held = ((*x * 40. + 1024.5) as i32 - 1024) as f32 * (1. / 40.); }
                *x = self.held;
            }
        }
        if self.at.cut < 15000. {
            let k = pole(self.at.cut, sr);
            for x in &mut b { self.wall.0 += (*x + 1e-18 - self.wall.0) * k; self.wall.1 += (self.wall.0 - self.wall.1) * k; *x = self.wall.1; }
        }
        let pan = (self.at.pan + t.pan).clamp(-1., 1.);
        if self.late.is_nan() { self.late = (pan * bus.head).round(); }
        bus.add(&b, &mut self.past, &mut self.late, t.amp * self.at.gain, pan, t.send * self.at.wet);
        bus.nook(self.line, &b, t.amp * self.at.gain * t.send, t.amp * self.at.gain * t.send * self.at.wet);
        // Struck and plucked things keep the books on their own decay; they are done when they can no longer be heard.
        let faded = matches!(t.src, Src::Strike(..) | Src::Pluck(_)) && self.age > t.a + t.h + 0.03 && b.iter().fold(0f32, |a, x| a.max(x.abs())) * t.amp * self.at.gain < 2e-5;
        if self.life == 0. || self.age > t.a + t.h && env < 3e-4 || faded { self.on = false; }
    }
}

/// A fixed choir of voices. `cap` of them may sound; the rest of the slots are where stolen ones finish fading.
pub struct Pool { voices: Vec<Voice>, cap: usize, sr: f32, pub dice: Dice,
    /// Whether voices may go at half the rate, and how late one must start to line up with the rest if it does.
    halves: bool, pub late: f32, /// Where what is added next is thrown back.
    pub line: u8 }

/// Whether a tone has nothing above about a fifth of the rate, so that it can be played at half of it. Generous on
/// the safe side: an upper partial or a sharp edge keeps it at the full rate.
fn calm(t: &Tone, at: &Place, sr: f32) -> bool {
    if t.crush > 0. || matches!(t.src, Src::Pulse(_)) { return false; }
    let low = if t.pass == Some(Pass::Low) { t.c.max(t.cto) * 2. } else { f32::INFINITY };
    let f = t.f.max(t.to);
    let top = match t.src {
        Src::Sine => f,
        Src::Tri => f * 7.,
        Src::Strike(body, _) => f * body.top(),
        Src::Choir(_) => 5500.,
        // The highest grain a cloud can strike, and its glassy partial.
        Src::Dust(c) => midi(rung(&c.chord, c.from.max(c.to) + 1.6) + 12. + c.warp).min(9000.) * 2.32,
        Src::Shower(s) => s.hi.max(s.lo) * s.ratio.max(1.),
        Src::Fm(ratio, index, _) => f * (1. + ratio * (index + 2.)),
        Src::Noise | Src::Grit(_) if t.pass == Some(Pass::Band) => t.c.max(t.cto) * 2.5,
        _ => f32::INFINITY,
    };
    top.min(low).min(at.cut * 1.5) * (1. + t.drive) < 0.19 * sr
}
impl Pool {
    pub fn new(cap: usize, spare: usize, sr: f32, seed: u32) -> Self {
        Pool { voices: (0..cap + spare).map(|_| Voice::new()).collect(), cap, sr, dice: Dice::new(seed), halves: false, late: 0., line: 0 }
    }
    /// Lets calm voices go at half the rate: see `run`.
    pub fn halving(mut self) -> Self { self.halves = true; self }
    pub fn sounding(&self) -> usize { self.voices.iter().filter(|v| v.on).count() }
    /// How many of those sounding are worked out at half the rate.
    pub fn slow(&self) -> usize { self.voices.iter().filter(|v| v.on && v.slow).count() }

    pub fn add(&mut self, mut t: Tone, at: Place, prio: u8) {
        if t.amp * at.gain < 4e-4 { return; }
        let l = t.loose;
        let shift = self.dice.jit(l);
        t.f *= shift;
        t.to *= shift;
        t.c *= self.dice.jit(l * 2.);
        t.d *= self.dice.jit(l * 3.);
        t.amp *= self.dice.jit(l * 3.);
        if t.at > 0. { t.at *= self.dice.jit(l * 2.); }
        t.at += at.late;
        // The least important, quietest voice makes way: one that has not begun is simply replaced, one that has fades out.
        if self.voices.iter().filter(|v| v.on && v.dying == 0.).count() >= self.cap {
            let worth = |v: &Voice| (v.prio, if v.age <= 0. { v.t.amp * v.at.gain } else { v.env * v.t.amp * v.at.gain });
            let Some(i) = (0..self.voices.len()).filter(|&i| self.voices[i].on && self.voices[i].dying == 0.)
                .min_by(|&a, &b| worth(&self.voices[a]).partial_cmp(&worth(&self.voices[b])).unwrap_or(std::cmp::Ordering::Equal)) else { return };
            if self.voices[i].prio > prio { return; }
            if self.voices[i].env == 0. { self.voices[i].on = false; } else { self.voices[i].dying = 0.2; }
        }
        let slow = self.halves && calm(&t, &at, self.sr);
        if slow { t.at += self.late; }
        if let Some(v) = self.voices.iter_mut().find(|v| !v.on) { (v.slow, v.line) = (slow, self.line); v.start(t, at, prio, if slow { self.sr * 0.5 } else { self.sr }, &mut self.dice); }
    }

    /// Lets everything go over about `s` seconds.
    pub fn release(&mut self, s: f32) { self.hush(u8::MAX, s); }
    /// The same for whatever matters this much or less.
    pub fn hush(&mut self, prio: u8, s: f32) {
        let k = BLOCK as f32 / self.sr / s.max(0.003);
        for v in &mut self.voices { if v.on && v.prio <= prio { if v.age < 0. { v.on = false; } else { v.dying = v.dying.max(k); } } }
    }

    pub fn run(&mut self, bus: &mut Bus) { for v in &mut self.voices { if v.on { v.run(bus, self.sr); } } }
    /// The same, with the calm voices into `low` at half the rate when it is given, and kept waiting when not.
    pub fn run_both(&mut self, bus: &mut Bus, low: Option<&mut Bus>) {
        for v in self.voices.iter_mut().filter(|v| v.on && !v.slow) { v.run(bus, self.sr); }
        if let Some(low) = low { for v in self.voices.iter_mut().filter(|v| v.on && v.slow) { v.run(low, self.sr * 0.5); } }
    }
}
