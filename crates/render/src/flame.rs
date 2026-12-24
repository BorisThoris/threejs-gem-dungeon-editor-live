//! Flames that stand: on a torch, in a brazier, round a hearth. What burns gives off gas from where its embers lie, the gas is as hot as
//! that stuff burns with the air it gets, rises for being hot, is drawn together by the air that comes in from the sides, cools, and
//! is dark smoke below `light::DARK`. How high a flame stands, how it leans and how its light wavers is what comes of that, and is
//! said nowhere. How much burns, and what, is the rules' (`gem_core::burning`); this only draws it, and nothing in the rules asks
//! for it. A light whose flame is not to be seen, behind glass or on a burning floor, goes by the same.

use crate::camera::V3;
use crate::grains::{Dot, dot};
use gem_core::burning::Fuel;
use gem_matter::light::{self, DARK};
use gem_matter::{GRAIN, V};

/// How high a flame stands on a bed of radius 1 that is all alight. It goes with the 0.4th power of what burns there.
const TALL: f32 = 2.66;
/// How fast hot gas gathers way, in units a second for every second.
const LIFTS: f32 = 3.;
/// A wide flame gives its gas in puffs, a small one flutters: so many a second, by the root of how wide it is.
const PUFFS: f32 = 1.5;
/// How many grains one the size of a torch's is made of, and the most any is.
const GRAINS: f32 = 100.;
const MOST: f32 = 235.;
/// How much hotter it is in its middle than at the rim, in degrees.
const HEART: f32 = 150.;
/// A turn that never comes back to where it has been: what breaks out next does so as far as may be from the last.
const ROUND: f32 = 2.399_963;
const SHARE: f32 = 0.618_034;

/// One flame as it is asked for in a frame.
pub struct Source<'a> {
    /// The same one frame after frame, and only that.
    pub key: u64,
    pub fuel: Fuel, /// How much of the air it could use comes to it, 0 to 1.
    pub air: f32, /// The middle of what burns; and where in it, if that is known, or else anywhere as far as the fuel is wide.
    pub at: V3, pub bed: &'a [V], /// What draws it to the side, and how restless the air is: 1 as in any room, 0 quite still.
    pub draught: (f32, f32), pub restless: f32, /// How many of its grains there are, 0 to 1.
    pub fine: f32, /// How far air from the sides draws it together: not at all along a blade.
    pub gathers: f32,
}
fn srgb(v: f32) -> u8 { (v.powf(1. / 2.2) * 255.).round() as u8 }
struct Gas { at: V, v: V, warm: f32, cools: f32 }
struct Flame { key: u64, asked: bool, at: V3, gas: Vec<Gas>, owed: f32, puff: f32, next: u32, start: f32, of: light::Flame, /// How much light it gives now, and has given for a while.
    now: f32, mean: f32, off: (f32, f32) }
#[derive(Default)]
pub struct Flames(Vec<Flame>);

impl Flames {
    pub fn forget(&mut self) { self.0.clear(); }
    /// Those nobody has asked for since the last time are out.
    pub fn begin(&mut self) { self.0.retain(|f| f.asked); for f in &mut self.0 { f.asked = false; } }
    /// Goes on with one for so many seconds, or begins it, as if it had burnt for a while.
    pub fn burn(&mut self, s: &Source, dt: f32) {
        let Some(of) = light::flame(s.fuel.of) else { return };
        let k = self.0.iter().position(|f| f.key == s.key).unwrap_or_else(|| {
            self.0.push(Flame { key: s.key, asked: true, at: s.at, gas: vec![], owed: 0., puff: 0., next: s.key as u32 % 997, start: 0., of, now: 0., mean: 0., off: (0., 0.) });
            let f = self.0.last_mut().unwrap();
            for _ in 0..60 { f.step(s, 1. / 40.); }
            f.mean = f.now;
            for _ in 0..80 { f.step(s, 1. / 40.); }
            self.0.len() - 1
        });
        let f = &mut self.0[k];
        // The air about whoever carries it goes along for the most part, but not all of it.
        let d = V(f.at[0] - s.at[0], f.at[1] - s.at[1], f.at[2] - s.at[2]) * 0.12;
        if d.dot(d) > 0. { for g in &mut f.gas { g.at = g.at + d; } }
        (f.asked, f.at, f.of) = (true, s.at, of);
        // A picture that came late is not one long leap.
        let mut left = dt.min(0.2);
        while left > 1e-5 { let d = left.min(1. / 30.); f.step(s, d); left -= d; }
    }
    /// How bright the light of one is beside what it mostly is, and how far its middle has gone from over the bed.
    pub fn light(&self, key: u64) -> Option<(f32, (f32, f32))> { self.0.iter().find(|f| f.key == key).map(|f| ((f.now / f.mean.max(1e-3)).clamp(0.5, 1.5), f.off)) }
    pub fn has(&self, key: u64) -> bool { self.0.iter().any(|f| f.key == key) }
    /// The same of the one that stands here.
    pub fn near(&self, x: f32, y: f32) -> Option<(f32, (f32, f32))> { self.0.iter().find(|f| f.key < 1 << 32 && (f.at[0] - x).hypot(f.at[1] - y) < 0.6).and_then(|f| self.light(f.key)) }
    /// `size`: of its grains, beside those of anything else.
    pub fn draw(&self, key: u64, fwd: V3, size: f32, out: &mut Vec<Dot>) {
        let Some(f) = self.0.iter().find(|f| f.key == key) else { return };
        let n = V(-fwd[0], -fwd[1], 0.3).norm();
        for (i, g) in f.gas.iter().enumerate() {
            let k = ((g.warm - DARK) / (f.start - DARK)).clamp(0., 1.2);
            // One grain of it is thinner than the whole flame, and of a deeper colour than the light they give together: least blue.
            let c = f.of.rgb(g.warm);
            let rgb = [c[0], c[1].powf(1.5), c[2].powi(2)].map(|c| srgb((c * (0.16 + 0.94 * k)).min(1.)));
            out.push(dot(g.at + V(f.at[0], f.at[1], f.at[2]), GRAIN * size * (0.75 + 0.55 * k.min(1.)), (i % 2) as u32, rgb, 240, n, 0, 0));
        }
    }
}

impl Flame {
    fn step(&mut self, s: &Source, dt: f32) {
        let Fuel { much, wide, .. } = s.fuel;
        let tall = TALL * (wide * wide * much * (0.15 + 0.85 * s.air)).powf(0.4);
        // As long as it takes to get up there.
        let life = (2. * tall / LIFTS).sqrt();
        // What a flame is said to burn at is the middle of what it goes through: where it breaks out it is hotter.
        self.start = DARK + (self.of.with(s.air) - DARK) * 1.55;
        let many = (GRAINS * (wide / 0.1) * (tall / 0.42).sqrt()).min(MOST) * s.fine;
        // Gas gathers under the flame until there is enough of it, and then goes up together.
        let was = self.puff;
        self.puff = (self.puff + dt * PUFFS / (2. * wide).sqrt()).fract();
        if self.puff < was { self.next += 7; }
        let gives = 1. + s.restless.min(1.5) * if self.puff < 0.5 { 0.3 } else { -0.3 };
        self.owed += many / life * gives.max(0.) * dt;
        // The puff goes off to the side it broke out on.
        let side = (self.next / 7) as f32 * ROUND;
        let drift = V(side.cos(), side.sin(), 0.) * (0.55 * s.restless * wide / life);
        while self.owed >= 1. {
            self.owed -= 1.;
            self.next = self.next.wrapping_add(1);
            let n = self.next as f32;
            let (a, u) = (n * ROUND, (n * SHARE).fract());
            let at = if s.bed.is_empty() { V(a.cos(), a.sin(), 0.) * (wide * u.sqrt()) } else { s.bed[(u * s.bed.len() as f32) as usize % s.bed.len()] };
            // Air gets at the rim of it first, and what is in the middle stays hot for longest.
            let rim = (at.0.hypot(at.1) / wide).min(1.);
            let lasts = life * (0.82 + 0.5 * (n * 0.7549).fract()) * (1.12 - 0.42 * rim);
            self.gas.push(Gas { at, v: drift + V(0., 0., 0.1), warm: self.start + HEART * (1. - rim), cools: (self.start + HEART * (1. - rim) - DARK) / lasts });
        }
        let pull = V(s.draught.0, s.draught.1, -0.35 * s.draught.0.hypot(s.draught.1)) * (1.9 * tall / (life * life));
        let draws = (2.6 / life * dt * s.gathers).min(1.);
        let (mut now, mut mid) = (0., (0., 0.));
        self.gas.retain_mut(|g| {
            g.warm -= g.cools * dt;
            if g.warm <= DARK { return false; }
            let k = (g.warm - DARK) / (self.start - DARK).max(1.);
            g.v = g.v + (V(0., 0., LIFTS * (0.4 + 0.9 * k)) + pull) * dt;
            g.at = g.at + g.v * dt;
            (g.at.0, g.at.1) = (g.at.0 - (g.at.0 - g.v.0 * life * 0.5) * draws, g.at.1 - (g.at.1 - g.v.1 * life * 0.5) * draws);
            now += k;
            mid = (mid.0 + g.at.0 * k, mid.1 + g.at.1 * k);
            true
        });
        self.now = now;
        if now > 0. { self.off = (mid.0 / now, mid.1 / now); }
        // What it mostly is follows what burns there within a few seconds, so one that is stirred up brightens and one that starves dims.
        self.mean += (now - self.mean) * (dt / 3.).min(1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;

    fn torch() -> Source<'static> { Source { key: 5, fuel: Fuel { of: Stuff::Tallow, much: 1., wide: 0.1, on: None }, air: 1., at: [3., 3., 1.5], bed: &[], draught: (0., 0.), restless: 1., fine: 1., gathers: 1. } }
    /// Height that nine in ten of its grains are below, how many there are, and how far its light goes from the lowest to the highest.
    fn see(s: &Source) -> (f32, usize, f32) {
        let mut f = Flames::default();
        let (mut lo, mut hi, mut tall, mut n) = (9f32, 0f32, 0., 0);
        for i in 0..600 {
            f.burn(s, 1. / 60.);
            let k = f.light(s.key).unwrap().0;
            (lo, hi) = (lo.min(k), hi.max(k));
            if i % 60 == 0 { let mut h: Vec<f32> = f.0[0].gas.iter().map(|g| g.at.2).collect(); h.sort_by(f32::total_cmp); n += h.len() / 10; tall += h[h.len() * 9 / 10] / 10.; }
        }
        (tall, n, hi - lo)
    }

    #[test]
    fn a_flame_is_what_burns_there() {
        let (tall, n, wavers) = see(&torch());
        println!("a torch: {tall} high, {n} grains, wavers {wavers}");
        assert!((0.25..0.6).contains(&tall) && (50..150).contains(&n) && (0.08..0.45).contains(&wavers));
        let pan = |much| Source { fuel: Fuel { of: Stuff::Wood, much, wide: 0.24, on: None }, ..torch() };
        let (low, high) = (see(&pan(0.21)), see(&pan(1.)));
        println!("a brazier: {low:?}, and seen to {high:?}");
        assert!(high.0 > low.0 * 1.4 && low.0 > tall * 0.8 && high.1 <= 300);
        // Less air: lower and less hot. Still air: it hardly moves.
        let choked = see(&Source { air: 0.2, ..torch() });
        let quiet = see(&Source { restless: 0., ..torch() });
        println!("choked {choked:?}, in still air {quiet:?}");
        assert!(choked.0 < tall * 0.85 && quiet.2 < wavers * 0.4);
    }
    #[test]
    fn a_draught_draws_it_and_one_nobody_asks_for_is_out() {
        let mut f = Flames::default();
        let s = Source { draught: (0.8, 0.), ..torch() };
        for _ in 0..200 { f.begin(); f.burn(&s, 1. / 60.); }
        assert!(f.light(5).unwrap().1.0 > 0.04);
        f.begin(); f.begin();
        assert!(f.light(5).is_none());
    }
}
