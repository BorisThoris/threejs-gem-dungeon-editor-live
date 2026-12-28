//! A throat, as a tube that sound runs through: something swings at its lower end, a tongue, a jaw and lips make it wide and
//! narrow, and at each place where it changes a part of the sound turns back. How long the tube is, what its walls are of and
//! what leaks out of it is the body's (`Throat`); how it moves is a `Track`. There is no recording in it and no word.
//!
//! The swing is the pulse of Fant and Liljencrants, and the tube is that of Kelly and Lochbaum, with the tongue as Neil Thapen
//! lays it in Pink Trombone (MIT). But flesh alone has folds that swing. Bone is blown and clicks, and stone is dragged over stone:
//! it sticks and slips. Nothing here allocates.

use crate::dsp::*;
use crate::throat::Throat;
use gem_matter::ring::Timbre;
use std::f32::consts::PI;

/// How a mouth is held at one moment. All of it is free of how big the mouth is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// Semitones over the middle of the voice, how loud, and how hard the folds are pressed: 0 breathes, 1 squeezes.
    pub note: f32, pub loud: f32, pub tense: f32,
    /// Breath that is only breath, and how much every other swing fails.
    pub air: f32, pub rough: f32,
    /// Where the back of the tongue lies, 0 at the throat and 1 at the teeth, and how far from the roof: 2 is close, 3.5 is flat.
    pub tongue: (f32, f32),
    /// How wide the lips are, 0 shut and 1.5 open; and where else it is narrow, and how wide it is there.
    pub lips: f32, pub shut: (f32, f32),
    /// How open the way through the nose is.
    pub nose: f32,
}
pub const REST: Pose = Pose { note: 0., loud: 0., tense: 0.6, air: 0., rough: 0., tongue: (0.40, 2.9), lips: 1.2, shut: (0.8, 1.5), nose: 0. };
impl Pose {
    fn mix(self, b: Pose, k: f32) -> Pose {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Pose { note: m(self.note, b.note), loud: m(self.loud, b.loud), tense: m(self.tense, b.tense), air: m(self.air, b.air), rough: m(self.rough, b.rough), tongue: (m(self.tongue.0, b.tongue.0), m(self.tongue.1, b.tongue.1)),
            lips: m(self.lips, b.lips), shut: (m(self.shut.0, b.shut.0), m(self.shut.1, b.shut.1)), nose: m(self.nose, b.nose) }
    }
}
/// A pose and when it is reached. `tap` is how hard hard jaws meet just then.
#[derive(Clone, Copy, Debug)]
pub struct Key { pub at: f32, pub pose: Pose, pub tap: f32 }

const KEYS: usize = 320;
/// All that a mouth does from the first breath to the last.
pub struct Track { pub keys: [Key; KEYS], pub n: usize, pub long: f32 }
impl Default for Track { fn default() -> Self { Track { keys: [Key { at: 0., pose: REST, tap: 0. }; KEYS], n: 0, long: 0. } } }
impl Track {
    pub fn clear(&mut self) { (self.n, self.long) = (0, 0.); }
    /// Keys come in the order of their time; what is too much is left out.
    pub fn key(&mut self, at: f32, pose: Pose) { self.tap(at, pose, 0.); }
    pub fn tap(&mut self, at: f32, pose: Pose, tap: f32) {
        if self.n == KEYS { return; }
        let at = at.max(self.long);
        self.keys[self.n] = Key { at, pose, tap };
        (self.n, self.long) = (self.n + 1, at);
    }
    /// All of it faster, so that it is over in time.
    pub fn within(&mut self, secs: f32) {
        if self.long <= secs || secs <= 0. { return; }
        let k = secs / self.long;
        for x in &mut self.keys[..self.n] { x.at *= k; }
        self.long = secs;
    }
}

/// Metres of a grown man's tube, and of sound in a second.
const MAN: f32 = 0.165;
const SOUND: f32 = 350.;
const CELLS: usize = 128;
const NOSE: usize = 40;
/// Samples between two looks at how the mouth is held.
const LOOK: usize = 4 * BLOCK;
const MODES: usize = 4;

/// One swing of what swings, by its shape.
#[derive(Clone, Copy, Default)]
struct Swing { te: f32, eps: f32, shift: f32, delta: f32, e0: f32, alpha: f32, omega: f32 }
impl Swing {
    fn of(tense: f32) -> Swing {
        let rd = (3. * (1. - tense)).clamp(0.5, 2.7);
        let (ra, rk) = (-0.01 + 0.048 * rd, 0.224 + 0.118 * rd);
        let rg = rk / 4. * (0.5 + 1.2 * rk) / (0.11 * rd - ra * (0.5 + 1.2 * rk));
        let tp = 1. / (2. * rg);
        let te = tp + tp * rk;
        let eps = 1. / ra;
        let shift = (-eps * (1. - te)).exp();
        let delta = 1. - shift;
        let low = -(te - tp) / 2. + ((shift - 1.) / eps + (1. - te) * shift) / delta;
        let omega = PI / tp;
        let s = (omega * te).sin();
        let alpha = (PI * s * low / (tp * 2.)).max(1e-6).ln() / (tp / 2. - te);
        Swing { te, eps, shift, delta, e0: -1. / (s * (alpha * te).exp()), alpha, omega }
    }
    #[inline(always)]
    fn at(&self, t: f32) -> f32 {
        const E: f32 = std::f32::consts::LOG2_E;
        if t > self.te { (self.shift - exp2(-self.eps * (t - self.te) * E)) / self.delta } else { self.e0 * exp2(self.alpha * t * E) * sine(wrap(self.omega * t / (2. * PI))) }
    }
}

/// How the tones of a body lie over its lowest.
fn ladder(t: Timbre) -> [f32; MODES] {
    match t {
        Timbre::Bone | Timbre::Wood => [1., 2.57, 4.95, 7.8], Timbre::Stone => [1., 1.72, 2.63, 4.1], Timbre::Iron => [1., 2.76, 5.4, 8.93],
        Timbre::Glass | Timbre::Crystal | Timbre::Bell => [1., 2.32, 4.25, 6.63], Timbre::Skin => [1., 1.59, 2.14, 2.65],
    }
}

pub struct Tube {
    sr: f32, dice: Dice, pub at: f32, key: usize,
    /// How the mouth is held, behind how it should be: a tongue is heavy.
    held: [Pose; 2], since: usize,
    n: usize, steps: usize, nose: usize,
    r: [f32; CELLS], l: [f32; CELLS], d: [f32; CELLS], a: [f32; CELLS], turns: [f32; CELLS], to: [f32; CELLS],
    nr: [f32; NOSE], nl: [f32; NOSE], nd: [f32; NOSE], nturns: [f32; NOSE],
    /// What turns back where the nose joins: of the throat, of the mouth and of the nose; and what it is on its way to.
    joint: [f32; 3], joint_to: [f32; 3],
    /// Where it is narrow enough to hiss, and how much.
    narrow: (usize, f32), was_shut: bool, puff: f32, tap: f32,
    phase: f32, hz: f32, swing: Swing, second: f32, amp: f32, odd: bool, drift: [f32; 3], aims: [f32; 3], wobble: f32, gargle: f32, flutter: [f32; 3], keeps: f32, scrape: f32, grind: f32, bubble: (f32, f32, f32),
    hiss: [Svf; 2], out: [Svf; 3], modes: [Svf; MODES], level: f32,
}

impl Tube {
    pub fn new(sr: f32) -> Tube {
        Tube { sr, dice: Dice::new(1), at: 0., key: 0, held: [REST; 2], since: 0, n: 44, steps: 2, nose: 28, r: [0.; CELLS], l: [0.; CELLS], d: [1.5; CELLS], a: [2.25; CELLS], turns: [0.; CELLS], to: [0.; CELLS],
            nr: [0.; NOSE], nl: [0.; NOSE], nd: [1.; NOSE], nturns: [0.; NOSE], joint: [0.; 3], joint_to: [0.; 3], narrow: (0, 0.), was_shut: false, puff: 0., tap: 0., phase: 0., hz: 100., swing: Swing::of(0.6), second: 0., amp: 1., odd: false,
            drift: [0.; 3], aims: [0.; 3], wobble: 0., gargle: 0., flutter: [0., 0.3, 0.7], keeps: 0.998, scrape: 0., grind: 0., bubble: (0., 0., 0.), hiss: Default::default(), out: Default::default(), modes: Default::default(), level: 0.05 }
    }
    /// Another throat, or the same with something new to say. `at` is how far into it one comes in: below 0 it has yet to arrive.
    pub fn begin(&mut self, at: f32, t: &Throat, seed: u32) {
        *self = Tube { dice: Dice::new(seed ^ t.seed), at, ..Tube::new(self.sr) };
        let long = MAN / t.mouth.max(0.05);
        let cells = |steps: f32| long * steps * self.sr / SOUND;
        self.steps = if cells(2.) > 88. { 1 } else { 2 };
        self.n = (cells(self.steps as f32) as usize).clamp(12, CELLS - 1);
        self.nose = (self.n * 28 / 44).clamp(8, NOSE - 1);
        for i in 0..self.nose {
            let x = 2. * i as f32 / self.nose as f32;
            self.nd[i] = if x < 1. { 0.4 + 1.6 * x } else { 0.5 + 1.5 * (2. - x) }.min(1.9);
        }
        for i in 1..self.nose { let (a, b) = (self.nd[i - 1] * self.nd[i - 1], self.nd[i] * self.nd[i]); self.nturns[i] = (a - b) / (a + b); }
        // What the chest and the skull are of rings along.
        let r = t.of.ring();
        let low = r.pitch / t.size.clamp(0.2, 4.);
        for (m, k) in self.modes.iter_mut().zip(ladder(r.timbre)) { m.set((low * k).min(self.sr * 0.4), (2. + 30. * r.decay * r.hard + 6. * r.hard).min(24.), self.sr); }
        self.hz = t.pitch;
        // How wide a tone of the tube is by what its walls take, in Hz: flesh gives way, bone does not, and stone still less.
        let wide = 46. * t.damps * t.damps * (1. - 0.72 * t.knock.min(1.)) + 80. * t.wet;
        self.keeps = exp2(-PI * wide / (self.steps as f32 * self.sr) * std::f32::consts::LOG2_E);
    }
    pub fn done(&self, track: &Track) -> bool { self.at > track.long + 0.25 }

    fn wants(&mut self, track: &Track) -> Pose {
        if track.n == 0 { return REST; }
        while self.key < track.n && track.keys[self.key].at <= self.at { self.tap = self.tap.max(track.keys[self.key].tap); self.key += 1; }
        if self.key == 0 { return track.keys[0].pose; }
        let a = track.keys[self.key - 1];
        let Some(b) = track.keys[..track.n].get(self.key) else { return Pose { loud: 0., air: 0., ..a.pose } };
        let k = ((self.at - a.at) / (b.at - a.at).max(1e-4)).clamp(0., 1.);
        a.pose.mix(b.pose, k * k * (3. - 2. * k))
    }

    /// Lays the tongue and the lips, and works out what turns back where.
    fn shape(&mut self, p: Pose, t: &Throat, first: bool) {
        let n = self.n;
        let x = |k: f32| k * n as f32;
        let (blade, tip, lip) = (x(10. / 44.) as usize, x(32. / 44.), x(39. / 44.) as usize);
        // Holes in the neck and water in it keep the throat from being one smooth tube.
        let gargle = 1. - 0.75 * t.wet * (0.5 + 0.5 * sine(wrap(self.gargle)));
        let narrow = 2. + (p.tongue.1 - 2.) / 1.5;
        let middle = x(0.23 + 0.50 * p.tongue.0);
        for i in 0..n {
            let f = i as f32;
            let mut d = if f < x(7. / 44.) { 0.6 } else if f < x(12. / 44.) { 1.1 * gargle } else { 1.5 };
            if i >= blade && i < lip {
                let turn = 1.1 * PI * (middle - f) / (tip - blade as f32).max(1.);
                let edge = if i == blade || i + 2 == lip { 0.94 } else if i + 1 == lip { 0.8 } else { 1. };
                d = 1.5 - (3.2 - narrow) * turn.cos() * edge;
            }
            if i >= lip { d = d.min(p.lips.max(0.) * 1.1); }
            let off = (f - x(p.shut.0)).abs() / x(5. / 44.).max(1.5);
            if off < 1. && p.shut.1 < d { d = p.shut.1 + (d - p.shut.1) * 0.5 * (1. - (PI * off).cos()); }
            self.d[i] = d.max(0.);
        }
        self.turns = self.to;
        for i in 0..n { self.a[i] = self.d[i] * self.d[i]; }
        for i in 1..n { self.to[i] = if self.a[i] <= 0. { 0.999 } else { (self.a[i - 1] - self.a[i]) / (self.a[i - 1] + self.a[i]).max(1e-6) }; }
        let j = self.joins();
        let v = 0.01 + 0.45 * p.nose;
        let (up, on, nose) = (self.a[j], self.a[j + 1], v * v);
        let sum = up + on + nose;
        self.joint = self.joint_to;
        self.joint_to = [(2. * up - sum) / sum, (2. * on - sum) / sum, (2. * nose - sum) / sum];
        if first { (self.turns, self.joint) = (self.to, self.joint_to); }
        // The narrowest place before the lips' end hisses if it is open a little.
        let from = blade;
        let (at, least) = (from..n).map(|i| (i, self.d[i])).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((n - 1, 1.));
        self.narrow = (at.min(n - 2), (8. * (0.7 - least)).clamp(0., 1.) * (30. * (least - 0.12)).clamp(0., 1.));
        let shut = least < 0.1;
        // What was held back comes out at once.
        if self.was_shut && !shut { self.puff = 0.22; }
        self.was_shut = shut;
    }
    fn joins(&self) -> usize { (self.n * 17 / 44).max(3) }

    fn look(&mut self, track: &Track, t: &Throat) {
        let first = self.held[0].loud == 0. && self.key == 0;
        let want = self.wants(track);
        let dt = LOOK as f32 / self.sr;
        // Big mouths are slow, and so are those of stone.
        let k = 1. - (-dt / (0.013 * t.size.clamp(0.3, 2.5).sqrt())).exp();
        self.held[0] = if first { want } else { self.held[0].mix(want, k) };
        self.held[1] = if first { want } else { self.held[1].mix(self.held[0], k) };
        // Nothing alive holds still: it drifts, and trembles if it is afraid.
        for i in 0..3 {
            if self.dice.chance(dt * [4., 9., 2.3][i]) { self.aims[i] = self.dice.bi(); }
            self.drift[i] += (self.aims[i] - self.drift[i]) * (dt * [9., 20., 5.][i]).min(1.);
        }
        self.wobble = wrap(self.wobble + dt * (5.4 + self.drift[2]));
        self.gargle = wrap(self.gargle + dt * (19. + 9. * self.drift[1]));
        self.shape(self.held[1], t, first);
    }

    pub fn run(&mut self, track: &Track, t: &Throat, b: &mut Buf) {
        *b = [0.; BLOCK];
        if self.at < 0. { self.at += BLOCK as f32 / self.sr; return; }
        if self.since.is_multiple_of(LOOK) { self.look(track, t); self.since = 0; }
        let p = self.held[1];
        // Three slow waves that never meet keep a held note alive; chance alone would only make it hoarse.
        let dt = BLOCK as f32 / self.sr;
        let mut flutters = 0.;
        for (w, hz) in self.flutter.iter_mut().zip([12.7, 7.1, 4.7]) { *w = wrap(*w + hz * dt); flutters += sine(*w); }
        let bends = flutters * (0.085 + 0.10 * t.shakes) + self.drift[0] * 0.35 + sine(self.wobble) * 0.75 * t.shakes;
        let hz = (t.pitch * exp2((p.note + bends) / 12.)).clamp(16., 0.12 * self.sr);
        let rough = (p.rough + t.rough).min(1.);
        let tense = (p.tense + 0.45 * (t.push - 0.5) + 0.22 * t.knock).clamp(0.05, 0.97);
        let loud = p.loud * (1. + 0.35 * t.shakes * sine(wrap(self.wobble + 0.3))).max(0.) * tense.powf(0.25);
        let air = (p.air + p.loud * (0.10 + 0.55 * t.breath) * (1. - tense.sqrt()) + 0.18 * t.holes * p.loud + 0.22 * t.knock * (1. - t.of.ring().grit) * p.loud).min(1.5);
        let (n, j, m) = (self.n, self.joins(), self.nose);
        // What a wall does not give back: flesh takes some, cloth takes much, bone and iron next to nothing.
        let keeps = self.keeps;
        let leaks = 1. - 0.16 * t.holes;
        let bottom = 0.92 + 0.05 * t.knock.min(1.);
        let lips = -(0.97 - 0.05 * (p.lips / 1.5).min(1.));
        // How much of the voice is folds, and how much is something hard that is blown over or dragged.
        let folds = 1. - 0.72 * t.knock.min(1.);
        let drags = t.knock.min(1.) * loud;
        // Big stone grinds low, bone clatters, and glass is as sharp as it can be.
        let dull = 1. - exp2(-2. * PI * (t.of.ring().pitch * 4. / t.size.max(0.2)).min(12000.) / self.sr * std::f32::consts::LOG2_E);
        let slips = exp2(-1. / ((0.0016 + 0.0022 * t.of.ring().grit) * self.sr) * 1.4427);
        let fades = exp2(-1. / (0.0045 * self.sr));
        self.hiss[0].set((1100. * t.mouth.sqrt()).min(self.sr * 0.3), 0.4, self.sr);
        self.hiss[1].set((2400. * t.mouth).min(self.sr * 0.3), 0.6, self.sr);
        for (i, y) in b.iter_mut().enumerate() {
            self.phase += self.hz / self.sr;
            if self.phase >= 1. {
                self.phase -= 1.;
                self.odd = !self.odd;
                let fails = if self.odd { rough } else { 0. };
                self.hz = hz * (1. + self.dice.bi() * (0.003 + 0.07 * rough + 0.15 * t.knock * t.of.ring().grit.max(0.2))) / (1. + 0.12 * fails);
                self.amp = (1. - 0.6 * fails) * (1. + self.dice.bi() * (0.05 + 0.25 * rough + 0.35 * t.knock));
                self.swing = Swing::of(tense);
                self.scrape = self.amp;
            }
            let noise = self.dice.bi();
            // Breath comes in time with the swing.
            let open = 0.35 + 0.65 * sine(wrap(self.phase * 0.5)).max(0.);
            let mut voice = self.swing.at(self.phase) * loud * self.amp * folds;
            self.grind += (noise - self.grind) * dull;
            voice += self.grind * self.scrape * drags * 0.85 / dull.sqrt();
            self.scrape *= slips;
            // Now and then something rises through what is wet, and is higher the nearer it comes.
            if t.wet > 0.05 {
                let (phase, hz, left) = &mut self.bubble;
                if *left <= 0. && self.dice.unit() < 11. * t.wet / self.sr { (*hz, *left) = (300. + 700. * self.dice.unit(), 1.); }
                if *left > 0. { *hz *= 1. + 28. / self.sr; *left -= 38. / self.sr; *phase = wrap(*phase + *hz / self.sr); voice += sine(*phase) * *left * (1. - *left) * 4. * 0.5 * t.wet * loud; }
            }
            // Ether has a second voice in the same throat, a fifth over the first and never quite in tune.
            if t.ether > 0.05 {
                self.second = wrap(self.second + self.hz * (1.5 + 0.006 * self.drift[2]) / self.sr);
                voice += self.swing.at(self.second) * loud * 0.32 * t.ether * (0.7 + 0.3 * self.drift[1]);
            }
            voice += self.hiss[0].band(noise) * air * open * 0.6;
            let rub = self.hiss[1].band(noise) * self.narrow.1 * (0.25 * p.loud + p.air) * 0.35 + noise * self.puff * 0.5 * p.loud.max(0.3);
            self.puff *= fades;
            let jaw = noise * self.tap;
            self.tap *= fades;
            let k = ((self.since + i) as f32 + 0.5) / LOOK as f32;
            let joint: [f32; 3] = std::array::from_fn(|q| self.joint[q] + (self.joint_to[q] - self.joint[q]) * k);
            let mut out = 0.;
            for _ in 0..self.steps {
                out += self.step(voice, rub, k, joint, (n, j, m), (keeps, leaks, bottom, lips));
            }
            out /= self.steps as f32;
            *y = out + jaw * 0.25 * t.knock;
        }
        self.since += BLOCK;
        self.body(t, b, p.loud);
        self.at += BLOCK as f32 / self.sr;
    }

    /// Sound goes one cell on, both ways.
    #[inline(always)]
    fn step(&mut self, voice: f32, rub: f32, k: f32, joint: [f32; 3], (n, j, m): (usize, usize, usize), (keeps, leaks, bottom, lips): (f32, f32, f32, f32)) -> f32 {
        let (r, l) = (&mut self.r, &mut self.l);
        let at = self.narrow.0;
        r[at] += rub * 0.5;
        l[at] += rub * 0.5;
        let (mut jr, mut jl) = ([0f32; CELLS], [0f32; CELLS]);
        jr[0] = l[0] * bottom + voice;
        for i in 1..n {
            let turn = self.turns[i] + (self.to[i] - self.turns[i]) * k;
            let w = turn * (r[i - 1] + l[i]);
            jr[i] = r[i - 1] - w;
            jl[i - 1] = l[i] + w;
        }
        jl[n - 1] = r[n - 1] * lips;
        // Three ways meet where the nose joins.
        let (up, on, side) = (r[j], l[j + 1], self.nl[0]);
        jl[j] = joint[0] * up + (1. + joint[0]) * (side + on);
        jr[j + 1] = joint[1] * on + (1. + joint[1]) * (side + up);
        let into = joint[2] * side + (1. + joint[2]) * (on + up);
        for i in 0..n { r[i] = jr[i] * keeps + 1e-18; l[i] = jl[i] * keeps; }
        r[2] *= leaks;
        l[2] *= leaks;
        let (mut nr, mut nl) = ([0f32; NOSE], [0f32; NOSE]);
        nr[0] = into;
        for i in 1..m { let w = self.nturns[i] * (self.nr[i - 1] + self.nl[i]); nr[i] = self.nr[i - 1] - w; nl[i - 1] = self.nl[i] + w; }
        nl[m - 1] = self.nr[m - 1] * -0.9;
        for i in 0..m { self.nr[i] = nr[i] * 0.997; self.nl[i] = nl[i] * 0.997; }
        r[n - 1] + self.nr[m - 1]
    }

    /// What is around the tube: a chest that rings along, a helm before the mouth, and lungs or none.
    fn body(&mut self, t: &Throat, b: &mut Buf, loud: f32) {
        let sr = self.sr;
        let dry = 1. - 0.45 * t.rings;
        self.out[0].set(t.floor * 0.8, 0.7, sr);
        self.out[1].set((9500. * (1. - 0.72 * t.mask)).min(sr * 0.4), 0.6, sr);
        self.out[2].set(820. / t.size.clamp(0.4, 2.5).sqrt(), 2.2, sr);
        let mut sum = 0.;
        for x in b.iter_mut() {
            let rung: f32 = self.modes.iter_mut().zip([1., 0.7, 0.5, 0.3]).map(|(m, g)| m.band(*x) * g).sum();
            let mut y = *x * dry + rung * t.rings * 1.6;
            if t.mask > 0.01 { y += self.out[2].band(y) * t.mask * 0.9; }
            *x = y;
            sum += y * y;
        }
        self.out[0].run(Pass::High, b);
        self.out[1].run(Pass::Low, b);
        // A mouth that opens is louder, but not ten times: whoever speaks minds how loud he is. Nobody can at once.
        let now = (sum / BLOCK as f32).sqrt();
        // While nothing is said he does not come nearer, or a breath would be as loud as a word.
        let k = if now > self.level { 0.03 } else if loud > 0.3 { 0.0025 } else { 0. };
        self.level += (now - self.level) * k;
        let g = 0.17 / (self.level + 0.035).powf(0.65) * (0.45 + 1.1 * t.push);
        for x in b { *x = soft(*x * g * 0.9) * 1.1; }
    }
}
