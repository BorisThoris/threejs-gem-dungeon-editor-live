//! Smoke and steam that have just come out: a billow still hangs together, and has a place, a size and so much in it. It is flung out,
//! swells, rises, keeps off the walls, and lets go of what it holds until all of that hangs over the tiles like the rest (`smoke`).
//! Whoever looks through one sees as much less as the way through it is long and thick, the player as much as those after them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::smoke::{HANGS, KINDS, airs, kind_of};
use crate::state::*;
use crate::tuning::{DT, billows::*, flakes::{BOMB_EACH, BOMB_SMOKE, POWDER, POWDER_EACH}, gas::ROOM};
use gem_matter::{Stuff, V};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Billow { /// Which of `HANGS`.
    pub kind: u8, pub at: V, pub v: V, pub r: f32, /// Tilefuls that are in it yet, and the most of that a tile is given.
    pub holds: f32, each: f32, pub age: f32, /// A number of its own, under 60, for whoever draws it.
    pub one: u8 }
crate::pack::pack!(Billow { kind, at, v, r, holds, each, age, one });
impl Billow {
    pub fn stuff(&self) -> Stuff { HANGS[self.kind as usize] }
    /// What its middle takes of the light on a tile's length, as a power of e. From there it thins out to nothing at its edge.
    pub fn takes(&self) -> f32 {
        let fine = if self.stuff() == Stuff::Ash { 1. + FINE * (-self.age / CLOTS).exponential() } else { 1. };
        crate::lightway::TAKES * airs(self.kind as usize).hides * fine * self.holds * ROOM * 15. / (8. * PI * self.r.raised(3))
    }
    /// What it takes on the way from `a` to `b`, which is the player's face at `a`. `billow` in `fx.wgsl` is the same.
    pub fn hides(&self, a: V, b: V) -> f32 {
        let far = (b - a).len();
        if far < 1e-3 { return 0.; }
        let (way, o) = ((b - a) * (1. / far), self.at - a);
        let mid = o.dot(way);
        let e = 1. - (o.dot(o) - mid * mid) / (self.r * self.r);
        if e <= 0. { return 0.; }
        let h = self.r * e.sqrt();
        let (from, to) = ((mid - h).larger(0.) - mid, (mid + h).smaller(far) - mid);
        if to <= from { return 0.; }
        self.takes() * (e * (to - from) - (to.raised(3) - from.raised(3)) / (3. * self.r * self.r)) * parted(mid.clamp(0., far))
    }
    /// For whoever reads it back.
    /// How thick it is about a point, 0 to 1: all of it in the middle, and nothing at its skin.
    pub(crate) fn about(&self, x: f32, y: f32, z: f32) -> f32 { let d = (V(x, y, z) - self.at).len() / self.r; if d < 1. { self.each.smaller(1.) * (1. - d * d) } else { 0. } }
    pub(crate) fn sane(&self, w: f32, h: f32) -> bool { (self.kind as usize) < KINDS && (0. ..w).contains(&self.at.0) && (0. ..h).contains(&self.at.1) && self.r > 0.01 && self.r < 20. && (0. ..=100.).contains(&self.holds) && [self.at.2, self.v.0, self.v.1, self.v.2, self.each, self.age].iter().all(|v| v.is_finite()) }
    pub(crate) fn decides(&self, mut n: impl FnMut(u64)) { n(self.kind as u64); for v in [self.at.0, self.at.1, self.at.2, self.v.0, self.v.1, self.v.2, self.r, self.holds, self.each, self.age] { n(v.to_bits() as u64); } }
}
/// Whoever stands in one parts it about their face, but only just.
fn parted(s: f32) -> f32 { let t = ((s - PARTS.0) / (PARTS.1 - PARTS.0)).clamp(0., 1.); t * t * (3. - 2. * t) }

impl World {
    pub fn billows(&self) -> &[Billow] { &self.smoke.billows }
    /// So many tilefuls of what hangs in the air come out at a point, `at.2` over the ground there, and go off by `v`. In the end no tile
    /// has more of it than `each`.
    pub(crate) fn billow(&mut self, stuff: Stuff, at: V, much: f32, each: f32, v: V) {
        let Some(kind) = kind_of(stuff) else { return };
        let at = V(at.0, at.1, at.2 + self.floor.ground_at(at.0, at.1));
        // What boils comes a little at a time, and goes into what is there already.
        if let Some(b) = self.smoke.billows.iter_mut().find(|b| b.kind == kind as u8 && b.age < JOINS && (b.at - at).len() < b.r) { b.holds += much; b.each = b.each.larger(each); return; }
        if much < LEAST { return self.gas_pour(stuff, at.0, at.1, much, each); }
        if self.smoke.billows.len() >= MOST { let b = self.smoke.billows.remove(0); self.gas_pour(b.stuff(), b.at.0, b.at.1, b.holds, b.each); }
        self.smoke.billows.push(Billow { kind: kind as u8, at, v, r: wide(much) * STARTS, holds: much, each, age: 0., one: ((at.0 * 97.7 + at.1 * 33.1 + at.2 * 11.3).rem_euclid(1.) * 60.) as u8 });
    }
    /// Powder goes out from the firing side, below the sight, and drifts away along the barrel.
    pub(crate) fn powder_smokes(&mut self, face: f32, k: f32) {
        let p = &self.player;
        let (x, y, z) = (p.x, p.y, p.z + p.eyes() - POWDER_LOW);
        let side = if p.weapon_hand() == crate::wield::Hand::Left { -1. } else { 1. };
        let (dx, dy, slope) = (face.cosine(), face.sine(), self.sim.pitch.tangent());
        for (ahead, across, speed, drift) in POWDER_WAKE {
            let line = face + (side * across).arctangent2(ahead);
            let reach = ahead.hypotenuse(across);
            let climb = slope * ahead / reach;
            let clear = crate::nav::flight(&self.floor, (x, y, z), line, climb, reach + POWDER_ROOM);
            let d = reach.smaller((clear - POWDER_ROOM).larger(0.));
            let (x, y) = (x + line.cosine() * d, y + line.sine() * d);
            let on = self.floor.ground_at(x, y);
            let lo = on + POWDER_ROOM;
            let hi = (self.floor.ceil_at(x, y) - POWDER_ROOM).larger(lo);
            let high = (z + climb * d).clamp(lo, hi) - on;
            let v = V(dx * speed - dy * side * drift, dy * speed + dx * side * drift, slope * speed);
            self.billow(Stuff::Ash, V(x, y, high), POWDER * k * 0.5, POWDER_EACH, v);
        }
    }
    /// A bomb: most of it stands over the seat of the blast, and the rest is thrown out to three sides.
    pub(crate) fn bomb_smokes(&mut self, x: f32, y: f32) {
        self.billow(Stuff::Ash, V(x, y, 0.5), BOMB_SMOKE * 0.4, BOMB_EACH, V(0., 0., 1.6));
        let turn = (x * 7.3 + y * 3.1).fract() * PI;
        for n in 0..3 { let a = turn + n as f32 * PI * 2. / 3.; self.billow(Stuff::Ash, V(x + a.cosine() * 0.9, y + a.sine() * 0.9, 0.6), BOMB_SMOKE * 0.2, BOMB_EACH, V(a.cosine() * 2.6, a.sine() * 2.6, 0.7)); }
    }
    pub(crate) fn billows_step(&mut self) {
        if self.smoke.billows.is_empty() { return; }
        let mut all = std::mem::take(&mut self.smoke.billows);
        all.retain_mut(|b| self.billow_goes(b));
        all.append(&mut self.smoke.billows);
        self.smoke.billows = all;
    }
    /// One step. Says whether it still hangs together.
    fn billow_goes(&mut self, b: &mut Billow) -> bool {
        b.age += DT;
        let slows = (-DRAG * DT).exponential();
        b.v = V(b.v.0 * slows, b.v.1 * slows, b.v.2 * slows + RISES * airs(b.kind as usize).rises * (1. - slows));
        let to = b.at + b.v * DT;
        if self.airy(self.floor.idx(to.0, to.1)) { b.at = to; } else { (b.v.0, b.v.1) = (0., 0.); b.at.2 = to.2; }
        // It swells to what it has room for, off the walls and between floor and roof; where there are walls on both sides it stays as it is.
        let r = b.r + ((wide(b.holds) - b.r).larger(0.) * SWELLS + SPREADS) * DT;
        let shut = |x: f32, y: f32| !self.airy(self.floor.idx(x, y));
        let (w, e, n, s) = (shut(b.at.0 - r, b.at.1), shut(b.at.0 + r, b.at.1), shut(b.at.0, b.at.1 - r), shut(b.at.0, b.at.1 + r));
        if !(w && e || n && s) { b.r = r; }
        let off = |low: bool, high: bool| (low as i32 - high as i32) as f32 * KEEPS_OFF * DT;
        let to = V(b.at.0 + off(w, e), b.at.1 + off(n, s), b.at.2);
        if self.airy(self.floor.idx(to.0, to.1)) { b.at = to; }
        let i = self.floor.idx(b.at.0, b.at.1);
        let (low, high) = (self.floor.ground[i] + b.r * 0.5, self.floor.ceil[i] - b.r * 0.5);
        b.at.2 = if low < high { b.at.2.clamp(low, high) } else { (low + high) * 0.5 };
        if b.age < HOLDS { return true; }
        let goes = b.holds * (1. - 0.5f32.power_of(DT / (HALF * airs(b.kind as usize).lasts)));
        let all = b.holds - goes < LEAST;
        b.holds -= goes;
        self.gas_pour(b.stuff(), b.at.0, b.at.1, if all { goes + b.holds } else { goes }, b.each);
        !all
    }
    /// What the billows between the player's face and a point take of the light, as a power of e.
    pub(crate) fn billows_hide(&self, face: V, to: V) -> f32 { self.smoke.billows.iter().map(|b| b.hides(face, to)).sum() }
}
/// How wide so many tilefuls are as they come out.
fn wide(much: f32) -> f32 { (much * ROOM * 3. / (4. * PI * DENSE)).cube_root() }

#[cfg(test)]
mod tests {
    use super::*;

    /// A bomb between two people keeps them from seeing each other, and a shot for a moment; and then it clears.
    #[test]
    fn it_hides_while_it_is_thick() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.boom(9.5, 6.5);
        for _ in 0..30 { w.billows_step(); }
        let (a, b) = ((9.5, 9.9, 1.25), (9.5, 4.5, 1.25));
        assert!(w.air_hides(a, b));
        assert!(!w.air_hides(a, (9.5, 7.9, 1.25)), "never at arm's length");
        for _ in 0..60 * 30 { w.billows_step(); }
        assert!(w.billows().is_empty());
    }
    /// All that comes out in one hangs over the tiles in the end.
    #[test]
    fn nothing_of_it_is_lost() {
        let mut w = World::lab(5);
        w.billow(Stuff::Ash, V(9.5, 6.5, 1.), 2., 0.7, V(1., 0., 0.));
        for _ in 0..60 * 30 { w.billows_step(); }
        assert!((w.smoke.came[0] - 2.).abs() < 0.02, "{}", w.smoke.came[0]);
    }
    #[test]
    fn it_stays_out_of_the_walls() {
        let mut w = World::lab(5);
        w.billow(Stuff::Ash, V(9.5, 6.5, 1.), 3., 0.7, V(-9., 3., 0.));
        for _ in 0..60 * 6 { w.billows_step(); for b in w.billows() { assert!(w.floor.tile(b.at.0, b.at.1).open()); } }
    }
}
