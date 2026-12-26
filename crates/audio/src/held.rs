//! Sounds that last as long as the thing making them. Each has one level per frame from the game and a small synth of
//! its own here; at a level of nothing it costs nothing and forgets everything.

use crate::dsp::*;
use crate::voice::{Body, Bus, Past, Place, Pool, Src, T, Tone, rung};

mod open;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Hum {
    /// The room itself. x: biome.
    Air, /// The same for what begins next to it, where there is any of that.
    Air2,
    /// Braziers and torches.
    Fire, Water,
    /// x: 0 about its business .. 1 coming for you.
    Warden,
    Wisp, /// x: how much of its patience is used up.
    Sentry, Reaper, /// x: 0 calm .. 1 pounding.
    Heart, /// x: how much of the fuse has burned.
    Fuse, Bats, Moth, /// x: how near the nearest arm is.
    Arena, /// x: how far through its warning, 0 for none.
    Crown,
    /// A ward stone keeping the Warden out.
    Ward,
    /// Bonehands on their feet, nearest first, each in its own place. x: 1 when it means it.
    Bones, Bones2, Bones3,
    /// The Harrier's wings, the Cutpurse's purse, the claws of what is too quick on its feet to hear them singly, a
    /// Keeper's armour.
    Wings, Purse, Claws, Keeper,
    /// What is on fire that should not be. x: how much of it there is.
    Blaze, /// Loose grains on the move, by the swarm, each in its own place. x: the share the lantern pins.
    Crawl, Crawl2, Crawl3, Husk, /// Grains coming to rest. x: how thickly.
    Settle,
    /// Out of doors (`open`). x: how hard it blows; how hard it falls; how many times a second crickets chirp.
    Wind, Rain, Small,
    /// What grows, in the wind, on the left and on the right. x: 0 needles .. 1 grass.
    Leaves, Leaves2,
    /// Water that comes down (`open`). x: how much of it, from what runs off a step to a river over a cliff.
    Torrent,
}
pub const HUMS: usize = 34;
pub const ALL: [Hum; HUMS] = [Hum::Air, Hum::Air2, Hum::Fire, Hum::Water, Hum::Warden, Hum::Wisp, Hum::Sentry, Hum::Reaper, Hum::Heart, Hum::Fuse, Hum::Bats, Hum::Moth, Hum::Arena, Hum::Crown, Hum::Ward,
    Hum::Bones, Hum::Bones2, Hum::Bones3, Hum::Wings, Hum::Purse, Hum::Claws, Hum::Keeper, Hum::Blaze, Hum::Crawl, Hum::Crawl2, Hum::Crawl3, Hum::Husk, Hum::Settle,
    Hum::Wind, Hum::Rain, Hum::Small, Hum::Leaves, Hum::Leaves2, Hum::Torrent];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level { pub gain: f32, pub pan: f32, pub cut: f32, pub x: f32 }
pub const OFF: Level = Level { gain: 0., pan: 0., cut: 20000., x: 0. };
impl Default for Level { fn default() -> Level { OFF } }

#[derive(Clone, Copy)]
struct State { now: Level, f: [Svf; 4], p: [f32; 5], v: [f32; 3], timer: f32, wall: (f32, f32), dice: Dice, past: Past, late: f32 }

pub struct Held { all: [State; HUMS], sr: f32 }

/// The rumble under each biome: two bands of noise as (Hz, q, level), then how often something in it stirs.
const AIR: [[f32; 7]; 6] = [
    [190., 0.7, 0.30, 520., 3.0, 0.05, 0.10], // timber: close, dry, and it creaks
    [140., 0.8, 0.34, 330., 4.0, 0.08, 0.05], // stone: a long draught
    [240., 0.6, 0.20, 1900., 1.2, 0.030, 0.22], // moss: soft
    [110., 1.2, 0.36, 760., 5.0, 0.05, 0.45], // cistern: hollow
    [85., 0.9, 0.60, 420., 1.0, 0.08, 0.16], // ember: a furnace a long way down
    [160., 1.5, 0.26, 1150., 9.0, 0.06, 0.07], // bone: the draught has a voice in it
];

impl Held {
    pub fn new(sr: f32, seed: u32) -> Self {
        let mut d = Dice::new(seed);
        let all = std::array::from_fn(|_| State { now: OFF, f: Default::default(), p: std::array::from_fn(|_| d.unit()), v: [0.; 3], timer: 0., wall: (0., 0.), dice: Dice(d.next() | 1), past: [0.; 128], late: 0. });
        Held { all, sr }
    }
    pub fn quiet(&self) -> bool { self.all.iter().all(|s| s.now.gain == 0.) }

    /// `pool` takes the odd drip and creak that these throw off; `chord` is what the music is standing on.
    pub fn run(&mut self, to: &[Level; HUMS], chord: &[f32; 4], bus: &mut Bus, pool: &mut Pool) {
        let sr = self.sr;
        let k = 1. - fall(0.35, BLOCK as f32 / sr);
        for (i, s) in self.all.iter_mut().enumerate() {
            let t = to[i];
            if s.now.gain == 0. {
                if t.gain <= 0. { continue; }
                // Waking: start from silence but already in the right place.
                s.now = Level { gain: 1e-4, ..t };
                for f in &mut s.f { f.clear(); }
                s.wall = (0., 0.);
                s.past = [0.; 128];
                s.late = t.pan * bus.head;
                s.timer = s.dice.unit() * 2.;
            }
            let was = s.now.gain;
            ease(&mut s.now.gain, t.gain, k);
            // Something that has gone keeps its place while it fades.
            if t.gain > 0. { ease(&mut s.now.pan, t.pan, k); ease(&mut s.now.cut, t.cut, k); ease(&mut s.now.x, t.x, k); }
            let mut b = [0.; BLOCK];
            let send = voice(ALL[i], s, &mut b, sr, pool, chord);
            let n = s.now;
            let step = (n.gain - was) / BLOCK as f32;
            let mut g = was;
            for x in &mut b { g += step; *x *= g; }
            { let c = pole(n.cut, sr); for x in &mut b { s.wall.0 += (*x + 1e-18 - s.wall.0) * c; s.wall.1 += (s.wall.0 - s.wall.1) * c; *x = s.wall.1; } }
            bus.add(&b, &mut s.past, &mut s.late, 1., n.pan, send);
        }
    }
}

impl State {
    /// A slow wander in 0..1, new each time it is asked for the same slot: `p[i]` is its phase.
    fn sway(&mut self, i: usize, hz: f32, sr: f32) -> f32 { self.p[i] = wrap(self.p[i] + hz * BLOCK as f32 / sr); 0.5 + 0.5 * sine(self.p[i]) }
    /// True about `rate` times a second.
    fn due(&mut self, rate: f32, sr: f32) -> bool {
        self.timer -= BLOCK as f32 / sr;
        if self.timer > 0. { return false; }
        self.timer = (0.3 + 1.4 * self.dice.unit()) / rate.max(0.01);
        true
    }
    fn place(&self, gain: f32, wet: f32) -> Place { Place { gain: self.now.gain * gain, pan: self.now.pan, cut: self.now.cut, wet, late: 0. } }
}

/// Something that knocks as it goes: a run of small ones, spawned in the creature's own place.
fn patter(s: &mut State, pool: &mut Pool, sr: f32, every: f32, prio: u8, tone: impl Fn(f32) -> Tone) {
    s.timer = s.timer.min(every * 1.2) - BLOCK as f32 / sr;
    if s.timer > 0. { return; }
    s.timer = every * s.dice.jit(0.12);
    let (r, at) = (s.dice.unit(), s.place(1., 0.35));
    pool.add(tone(r), at, prio);
}

/// Fills `b` and returns how much of it goes to the room.
fn voice(h: Hum, s: &mut State, b: &mut Buf, sr: f32, pool: &mut Pool, chord: &[f32; 4]) -> f32 {
    let x = s.now.x;
    let hz = |m: f32| midi(m) / sr;
    match h {
        Hum::Wind => open::wind(s, b, sr), Hum::Rain => open::rain(s, b, sr), Hum::Torrent => open::torrent(s, b, sr), Hum::Small => open::small(s, b, sr), Hum::Leaves | Hum::Leaves2 => open::leaves(s, b, sr),
        Hum::Air | Hum::Air2 => {
            let a = &AIR[(x + 0.5).clamp(0., 5.) as usize];
            let (u, v) = (s.sway(0, 0.071, sr), s.sway(1, 0.113, sr));
            s.f[0].set(a[0] * (0.8 + 0.4 * u), a[1], sr);
            s.f[1].set(a[3] * (0.75 + 0.5 * v), a[4], sr);
            let (ga, gb) = (a[2] * (0.6 + 0.4 * v), a[5] * (0.2 + 0.8 * u * v));
            for y in b.iter_mut() { let n = s.dice.bi(); *y = s.f[0].low(n) * ga + s.f[1].band(n) * gb; }
            if s.due(a[6], sr) { stir(x, s, pool); }
            0.25
        }
        Hum::Fire => {
            let u = s.sway(0, 0.9, sr) * s.sway(1, 2.3, sr);
            s.f[0].set(180. + 240. * u, 0.8, sr);
            s.f[1].set(1500., 1.1, sr);
            s.f[2].set(3900., 1.5, sr);
            if s.due(7., sr) { s.v[0] = 0.3 + 0.7 * s.dice.unit(); }
            s.v[0] *= 0.985;
            let odds = ((30. + 700. * s.v[0] * s.v[0]) / sr * 4294967296.) as u32;
            for y in b.iter_mut() {
                let n = s.dice.bi();
                let c = if s.dice.next() < odds { s.dice.bi() * 3. } else { 0. };
                *y = s.f[0].low(n) * (0.4 + 0.4 * u) + s.f[1].band(c) * 0.9 + s.f[2].band(c) * 0.6;
            }
            0.12
        }
        Hum::Water => {
            // Three laps at rates that never line up.
            let laps = [s.sway(0, 0.37, sr), s.sway(1, 0.53, sr), s.sway(2, 0.83, sr)];
            s.f[0].set(330. + 260. * laps[0], 1.2, sr);
            s.f[1].set(820. + 500. * laps[1], 2.5, sr);
            let (g0, g1) = (0.35 * laps[0] * laps[1] + 0.05, 0.22 * laps[2] * laps[0]);
            for y in b.iter_mut() { let n = s.dice.bi(); *y = s.f[0].band(n) * g0 + s.f[1].band(n) * g1; }
            0.4
        }
        Hum::Warden => {
            // Two strings a hair apart and, as it closes, a third leaning on them a semitone up. Breath over the top.
            let breath = s.sway(0, 0.24 + 0.55 * x, sr);
            let shake = 1. - x * 0.45 * s.sway(1, 6.5, sr);
            s.f[0].set(110. + 170. * breath + 620. * x, 1.6, sr);
            s.f[1].set(340. + 420. * breath, 3., sr);
            s.f[2].set(2700., 2.2, sr);
            let (d0, d1, d2) = (hz(26.) * 2., hz(26.08) * 2., hz(27.) * 2.);
            let odds = ((14. + 40. * x) * breath / sr * 4294967296.) as u32;
            for y in b.iter_mut() {
                let o = saw(&mut s.p[2], d0) + saw(&mut s.p[3], d1) + saw(&mut s.p[4], d2) * x * 0.8;
                let n = s.dice.bi();
                let links = if s.dice.next() < odds { s.dice.bi() * 4. } else { 0. };
                *y = (soft(s.f[0].low(o) * 1.6) * 0.75 + s.f[1].band(n) * breath * (0.16 + 0.2 * x) + s.f[2].band(links) * 0.35) * shake;
            }
            if s.due(0.5 + x, sr) { let (f, at) = (900. + 1200. * s.dice.unit(), s.place(0.09, 0.3)); for i in 0..3 { pool.add(Tone { src: Src::Strike(Body::Iron, 0.4), f: f * (1. + 0.13 * i as f32), d: 0.22, amp: 1., at: i as f32 * 0.07, loose: 0.08, ..T }, at, 3); } }
            0.2
        }
        Hum::Wisp => {
            let (u, v) = (s.sway(0, 0.19, sr), s.sway(1, 5.1, sr));
            let f = hz(86. + 2. * (u * 3.).floor() + 0.25 * v);
            let g = 0.10 + 0.06 * v;
            for y in b.iter_mut() {
                *y = (sine(s.p[2]) + 0.6 * sine(s.p[3]) + 0.25 * sine(s.p[4])) * g;
                s.p[2] = wrap(s.p[2] + f);
                s.p[3] = wrap(s.p[3] + f * 1.4983);
                s.p[4] = wrap(s.p[4] + f * 2.006);
            }
            0.9
        }
        Hum::Sentry => {
            // Climbs an octave and a half as it makes up its mind, flickering faster all the way.
            let f = hz(57. + 18. * x);
            let beat = s.sway(0, 3.5 + 15. * x, sr);
            let g = 0.16 + 0.22 * x;
            s.f[0].set(700. + 2600. * x, 1.1, sr);
            for y in b.iter_mut() {
                let o = pulse(&mut s.p[1], f, 0.3) + pulse(&mut s.p[2], f * 1.007, 0.3) * 0.7 + sine(s.p[3]) * 0.6;
                s.p[3] = wrap(s.p[3] + f * 0.5);
                *y = s.f[0].low(o) * g * (0.45 + 0.55 * beat);
            }
            0.25
        }
        Hum::Reaper => {
            let (u, v) = (s.sway(0, 0.17, sr), s.sway(4, 4.3, sr));
            s.f[0].set(360. + 330. * u, 5., sr);
            s.f[1].set(860. + 280. * u, 7., sr);
            s.f[2].set(1500., 6., sr);
            let bend = 1. + 0.007 * v;
            let d = [hz(50.) * bend, hz(57.) * (2. - bend), hz(63. - 0.6 * u)];
            for y in b.iter_mut() {
                let o = saw(&mut s.p[1], d[0]) + saw(&mut s.p[2], d[1]) + 0.7 * saw(&mut s.p[3], d[2]);
                let n = s.dice.bi();
                *y = s.f[0].band(o) * 0.55 + s.f[1].band(o) * 0.4 + s.f[2].band(n) * 0.25 * u;
            }
            0.9
        }
        Hum::Heart => {
            s.timer -= BLOCK as f32 / sr;
            if s.timer <= 0. {
                s.timer = 60. / (58. + 74. * x);
                for (at, amp) in [(0., 0.8), (0.19 - 0.05 * x, 0.55)] { pool.add(Tone { f: 64., to: 40., slide: 0.05, a: 0.008, d: 0.16, amp, at, send: 0., drive: 0.3, ..T }, s.place(1., 0.), 6); }
            }
            0.
        }
        Hum::Fuse => {
            s.f[0].set(4200. + 2600. * x, 0.9, sr);
            s.f[1].set(1700., 1.5, sr);
            let u = 0.6 + 0.4 * s.sway(0, 11. + 14. * x, sr);
            for y in b.iter_mut() {
                let n = s.dice.bi();
                let c = if s.dice.next() < (260. / sr * 4294967296.) as u32 { n * 4. } else { 0. };
                *y = s.f[0].band(n) * 0.2 * u * (0.7 + 0.8 * x) + s.f[1].band(c) * 0.5;
            }
            0.15
        }
        Hum::Bats => {
            s.f[0].set(780., 0.9, sr);
            let (a, c) = (s.sway(0, 10.7, sr), s.sway(1, 13.1, sr));
            let g = 0.7 * (a * a * a + c * c * c);
            for y in b.iter_mut() { *y = s.f[0].band(s.dice.bi()) * g; }
            if s.due(4., sr) { let (f, at) = (4200. * s.dice.jit(0.15), s.place(0.14, 0.4)); pool.add(Tone { src: Src::Fm(2.02, 0.8, 0.2), f, to: f * 1.4, slide: 0.03, a: 0.005, h: 0.012, d: 0.05, ..T }, at, 3); }
            0.3
        }
        Hum::Moth => {
            s.f[0].set(420., 0.8, sr);
            let a = s.sway(0, 23., sr);
            let g = 0.7 * a * a * (0.3 + 0.7 * s.sway(1, 0.6, sr));
            for y in b.iter_mut() { *y = s.f[0].band(s.dice.bi()) * g; }
            0.1
        }
        Hum::Arena => {
            s.f[0].set(160. + 900. * x * x, 1.8, sr);
            let d = hz(38.);
            s.f[1].set(260. + 500. * x, 1., sr);
            for y in b.iter_mut() { *y = s.f[0].band(s.dice.bi()) * (0.15 + 1.2 * x * x) + s.f[1].low(saw(&mut s.p[1], d) + saw(&mut s.p[2], d * 1.4983)) * (0.04 + 0.08 * x); }
            0.25
        }
        Hum::Crown => {
            // A held breath: silent weight until a blow is coming, then a climb that stops exactly when it lands.
            let up = x * x;
            let f = hz(38. + 13. * up);
            s.f[0].set(130. + 2400. * up, 1.4, sr);
            s.f[1].set(500. + 3500. * x, 2.5, sr);
            let tremble = 1. - 0.5 * x * s.sway(0, 5. + 14. * x, sr);
            for y in b.iter_mut() {
                let o = saw(&mut s.p[1], f) + saw(&mut s.p[2], f * 1.0065) + saw(&mut s.p[3], f * 1.4983) * 0.6;
                *y = (s.f[0].low(o) * (0.16 + 0.24 * x) + s.f[1].band(s.dice.bi()) * 0.4 * up) * tremble;
            }
            0.3
        }
        Hum::Bones | Hum::Bones2 | Hum::Bones3 => {
            // A loose rattle, that goes on between its steps: those are events, and say what they fall on.
            s.f[0].set(1900., 1.4, sr);
            let odds = ((24. + 50. * x) / sr * 4294967296.) as u32;
            for y in b.iter_mut() { let c = if s.dice.next() < odds { s.dice.bi() * 4. } else { 0. }; *y = s.f[0].band(c); }
            0.3
        }
        Hum::Wings => {
            s.f[0].set(430., 0.9, sr);
            let a = s.sway(0, 4.6, sr);
            let g = 1.9 * a * a * a;
            for y in b.iter_mut() { *y = s.f[0].band(s.dice.bi()) * g; }
            0.3
        }
        Hum::Purse => {
            patter(s, pool, sr, 0.3, 4, |r| Tone { src: Src::Strike(Body::Glass, 0.5), f: 2600. + 2400. * r, d: 0.16, amp: 0.5, loose: 0.1, ..T });
            0.
        }
        Hum::Claws => {
            patter(s, pool, sr, 0.085, 2, |r| Tone { src: Src::Strike(Body::Wood, 0.6), f: 1500. + 900. * r, d: 0.025, amp: 0.45, loose: 0.15, ..T });
            0.
        }
        Hum::Keeper => {
            // Breath in a helmet.
            let a = s.sway(0, 0.27, sr);
            s.f[0].set(260. + 330. * a, 3.5, sr);
            s.f[1].set(190., 1., sr);
            for y in b.iter_mut() { let n = s.dice.bi(); *y = s.f[0].band(n) * a * a * 1.9 + s.f[1].low(n) * 0.25; }
            if s.due(0.35, sr) { let (f, at) = (420. + 300. * s.dice.unit(), s.place(0.3, 0.4)); pool.add(Tone { src: Src::Strike(Body::Iron, 0.4), f, d: 0.3, amp: 0.5, ..T }, at, 3); }
            0.35
        }
        Hum::Blaze => {
            // A torch crackles; a room on fire roars, and breathes in.
            let u = s.sway(0, 0.7 + x, sr) * s.sway(1, 1.9, sr);
            s.f[0].set(130. + (160. + 420. * x) * u + 160. * x, 0.9, sr);
            s.f[1].set(1200., 1., sr);
            s.f[2].set(3300., 1.4, sr);
            if s.due(5. + 9. * x, sr) { s.v[0] = 0.4 + 0.6 * s.dice.unit(); }
            s.v[0] *= 0.988;
            let odds = ((60. + 900. * s.v[0] * s.v[0]) / sr * 4294967296.) as u32;
            for y in b.iter_mut() {
                let n = s.dice.bi();
                let c = if s.dice.next() < odds { s.dice.bi() * 3. } else { 0. };
                *y = s.f[0].low(n) * (0.45 + 0.7 * x + 0.5 * u) + s.f[1].band(c) + s.f[2].band(c) * 0.6;
            }
            0.2
        }
        Hum::Crawl | Hum::Crawl2 | Hum::Crawl3 => {
            // Glass feet in a hurry over a thin hum. Pinned by the light it shivers where it is.
            let c = *chord;
            patter(s, pool, sr, 0.1 - 0.045 * x, 3, |r| Tone { src: Src::Strike(Body::Glass, 0.45), f: midi(rung(&c, 4. + 6. * r)), d: 0.06, amp: 0.55 - 0.2 * x, loose: 0.01, ..T });
            let (wob, breath) = (s.sway(0, 9. + 14. * x, sr), s.sway(1, 1.3, sr));
            let f = hz(rung(chord, 5. + 2. * x) + 0.35 * wob);
            let g = 0.13 * (0.25 + 0.75 * wob) * (0.5 + 0.5 * breath);
            for y in b.iter_mut() { *y = (sine(s.p[2]) + 0.45 * sine(s.p[3])) * g; s.p[2] = wrap(s.p[2] + f); s.p[3] = wrap(s.p[3] + f * 2.32); }
            0.35
        }
        Hum::Husk => {
            // A mouth made of other mouths: every syllable is somebody else's.
            if s.due(5. + 4. * x, sr) || s.v[0] == 0. { let r = s.dice.unit(); s.v[0] = [-24., -19., -17., -12., -29.][(r * 4.99) as usize] + s.dice.bi() * 0.8; s.v[1] = s.dice.unit(); }
            let to = s.v[1];
            ease(&mut s.v[2], to, 0.05);
            let (open, shut) = (s.v[2], s.sway(0, 3.1 + 2. * s.v[1], sr));
            s.f[0].set(290. + 420. * open, 5., sr);
            s.f[1].set(1500. - 650. * open, 6., sr);
            s.f[2].set(240., 0.8, sr);
            let f = hz(chord[0] + s.v[0]);
            let g = 0.35 + 0.65 * shut;
            for y in b.iter_mut() {
                let o = saw(&mut s.p[1], f) + 0.7 * saw(&mut s.p[2], f * 1.013);
                *y = (s.f[0].band(o) * 0.6 + s.f[1].band(o + 0.4 * s.dice.bi()) * 0.4 + s.f[2].low(o) * 0.1) * g;
            }
            0.35
        }
        Hum::Settle => {
            // Specks thrown at three little glasses, tuned.
            for (i, r) in [5., 8., 10.].into_iter().enumerate() { s.f[i].set(midi(rung(chord, r)), 22., sr); }
            s.f[3].set(2600., 1.2, sr);
            let odds = ((25. + 260. * x) / sr * 4294967296.) as u32;
            for y in b.iter_mut() {
                let c = if s.dice.next() < odds { s.dice.bi() * 5. } else { 0. };
                *y = (s.f[0].band(c) + s.f[1].band(c) * 0.8 + s.f[2].band(c) * 0.6) * 1.6 + s.f[3].band(c) * 0.5;
            }
            0.35
        }
        Hum::Ward => {
            let u = s.sway(0, 0.33, sr);
            let f = hz(62.);
            for y in b.iter_mut() {
                *y = (sine(s.p[1]) + 0.5 * sine(s.p[2]) * u + 0.35 * sine(s.p[3]) * (1. - u)) * 0.16;
                s.p[1] = wrap(s.p[1] + f);
                s.p[2] = wrap(s.p[2] + f * 1.5);
                s.p[3] = wrap(s.p[3] + f * 2.004);
            }
            0.5
        }
    }
}

/// What the empty room does now and then. All of it softer and higher, or shorter, than anything that can hurt you.
fn stir(biome: f32, s: &mut State, pool: &mut Pool) {
    let mut at = s.place(0.6, 0.9);
    at.pan = s.dice.bi() * 0.85;
    at.cut = 3200.;
    let r = s.dice.unit();
    match (biome + 0.5) as u32 {
        0 => pool.add(Tone { src: Src::Pulse(0.12), f: 44. + 30. * r, to: 60., slide: 0.4, pass: Some(Pass::Band), c: 600. + 300. * r, q: 6., a: 0.08, h: 0.25, d: 0.2, amp: 0.13, vib: (6., 1.5), ..T }, at, 1),
        // What drips there falls from the roof, where that is damp (`gem_core::drips`).
        2 | 3 => {}
        4 => for i in 0..2 { pool.add(Tone { src: Src::Grit(120.), pass: Some(Pass::Band), c: 1500. + 900. * r, a: 0.02, h: 0.1, d: 0.4, amp: 0.25, at: i as f32 * 0.2, ..T }, at, 1); },
        5 => for i in 0..3 { pool.add(Tone { src: Src::Strike(Body::Bone, 0.4), f: 500. + 600. * r, d: 0.06, amp: 0.1, at: i as f32 * 0.11, loose: 0.15, ..T }, at, 1); },
        _ => { pool.add(Tone { src: Src::Grit(70.), pass: Some(Pass::Band), c: 1100. + 700. * r, a: 0.02, h: 0.08, d: 0.3, amp: 0.25, ..T }, at, 1); pool.add(Tone { src: Src::Strike(Body::Stone, 0.4), f: 330. + 200. * r, d: 0.08, amp: 0.1, at: 0.15, ..T }, at, 1); }
    }
}
