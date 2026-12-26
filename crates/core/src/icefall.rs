//! Falling water in frost. Every tile's width of a fall has so much ice, which grows as that on a lake does (`lake::grown`), out of the
//! same cold: first where the sheet ends at the rock, and from ice inwards, and the slower the more water comes down there. What is
//! ice falls no more: `Fall::weighs` is of what still runs, and whoever is under it, the mist and the roar of it go by that.
//!
//! Where it stands thick nobody walks through, but it closes on nobody. When it goes, by warmth or by a blow, it goes in icicles, and
//! those fall as what they are: pieces of ice.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::stream::{Fall, Streams};
use crate::tuning::{DT, icefall::*, lake::{MOST, SKIN}, noise, sky::FREEZES, stream::VEILS};
use gem_matter::{Figure, Stuff, V};

impl Fall {
    /// How much of it is ice, 0 to 1.
    pub fn frozen(&self) -> f32 { (self.ice / WHOLE).smaller(1.) }
    fn shut(&self) -> bool { self.drop() > VEILS && self.frozen() >= SHUTS }
}

impl Streams {
    /// Feet may not go where it stands.
    pub(crate) fn ways(&self, f: &Floor, walk: &mut [bool], thru: &mut [bool]) {
        for l in self.falls.iter().filter(|l| l.shut()) { let (x, y) = l.lands(); let i = f.idx(x, y); (walk[i], thru[i]) = (true, true); }
    }
}

impl World {
    /// The fall beside one, on that side of it.
    fn fall_beside(&self, l: &Fall, side: f32) -> Option<usize> { self.streams.falls.iter().position(|o| o.dir == l.dir && (o.x - l.x - l.dir.1 * side).hypotenuse(o.y - l.y + l.dir.0 * side) < 0.1 && (o.lip - l.lip).abs() < 0.3) }
    /// How far from still water it is, as a lake would count it: tiles from the end of the sheet, and the rush of it.
    fn fall_far(&self, k: usize) -> u8 {
        let mut in_ = u8::MAX;
        for side in [-1., 1.] {
            let (mut n, mut at) = (0, k);
            while let Some(o) = self.fall_beside(&self.streams.falls[at], side) { (n, at) = (n + 1, o); }
            in_ = in_.smaller(n);
        }
        (in_ as f32 + RUSHES * self.streams.falls[k].much).smaller(200.) as u8
    }
    /// As much ice as the weather there has been would have made.
    pub(crate) fn icefall_lay(&mut self) {
        if !self.sky.on || self.streams.falls.is_empty() { return; }
        let far: Vec<u8> = (0..self.streams.falls.len()).map(|k| self.fall_far(k)).collect();
        let thick = crate::lake::Lake::thick_by(&self.sky, far.iter().copied().max().unwrap_or(0));
        for (l, far) in self.streams.falls.iter_mut().zip(far) { l.ice = thick[far as usize]; }
        self.sim.dirty = true;
    }
    pub(crate) fn icefall_step(&mut self) {
        if !self.sky.on || self.streams.falls.is_empty() { return; }
        let secs = TURN as f32 * DT;
        for k in 0..self.streams.falls.len() {
            if !(self.sim.beat + k as u32).is_multiple_of(TURN) { continue; }
            let l = self.streams.falls[k];
            let (x, y) = l.lands();
            let warm = self.about(x, y);
            if l.ice == 0. && warm > FREEZES { continue; }
            let sides = [-1., 1.].map(|s| self.fall_beside(&l, s));
            let holds = l.ice > 0. || sides.iter().any(|o| o.is_none_or(|o| self.streams.falls[o].ice > SKIN));
            if !holds { continue; }
            let mut ice = crate::lake::grown(l.ice, self.fall_far(k), warm, secs);
            // It does not close where somebody is.
            if ice > l.ice && !l.shut() && self.fall_met(x, y) { ice = ice.smaller(l.ice.larger(SHUTS * WHOLE - 0.01)); }
            self.fall_ice_is(k, ice);
            // What it loses comes off in pieces, one for so much.
            if ice < l.ice && (ice / SHEDS).ceil() < (l.ice / SHEDS).ceil() { self.icicle(k, false); }
        }
    }
    fn fall_met(&self, x: f32, y: f32) -> bool {
        let near = |a: f32, b: f32, r: f32| (a - x.floor() - 0.5).abs().larger((b - y.floor() - 0.5).abs()) < 0.55 + r;
        self.anybody(|p| near(p.x, p.y, crate::tuning::PLAYER_R)) || self.mobs.iter().any(|m| !m.gone && near(m.x, m.y, m.girth()))
    }
    fn fall_ice_is(&mut self, k: usize, ice: f32) {
        let l = &mut self.streams.falls[k];
        let was = l.shut();
        l.ice = ice.clamp(0., MOST);
        if l.shut() != was { self.sim.dirty = true; }
    }
    /// Something strikes it, `r` round a point. Says whether there was any ice.
    pub(crate) fn icefall_struck(&mut self, x: f32, y: f32, r: f32) -> bool {
        let hit: Vec<usize> = (0..self.streams.falls.len()).filter(|k| { let l = &self.streams.falls[*k]; let (a, b) = l.lands(); l.ice > SKIN && ((a - x).abs().larger((b - y).abs()) < 0.75 || (a - x).hypotenuse(b - y) < r) }).collect();
        for &k in &hit {
            self.fall_ice_is(k, self.streams.falls[k].ice - BLOW * r.larger(0.3));
            self.icicle(k, true);
        }
        if let Some(&k) = hit.first() { let (x, y) = self.streams.falls[k].lands(); self.emit(Ev::IceBreaks, x, y, 12. * hit.len() as f32); self.noise(x, y, noise::SPLASH, true); }
        !hit.is_empty()
    }
    /// A piece of it comes down from the edge. It costs whoever struck it nothing.
    fn icicle(&mut self, k: usize, theirs: bool) {
        let l = self.streams.falls[k];
        let (x, y) = l.lands();
        if l.drop() < VEILS || !self.anybody(|p| (x - p.x).hypotenuse(y - p.y) <= SEEN) || self.lost.iter().filter(|p| p.figure == Figure::Pillar && p.shard.as_ref().is_some_and(|s| s.of == Stuff::Ice)).count() >= LIE { return; }
        let mut d = Rng::named(self.seed ^ self.sim.beat.wrapping_mul(0x9e37_79b1) ^ k as u32, "icicle");
        let off = d.between(-0.35, 0.35);
        let (long, wide) = (d.between(0.6, 1.1), d.between(0.09, 0.14));
        // From not so high that nobody could get out of its way who heard it crack.
        let high = (l.lip - long - 0.2).smaller(l.foot + FROM) - self.floor.ground_at(x, y);
        let (vx, vy) = (l.dir.0 * 0.25, l.dir.1 * 0.25);
        self.events.push(Event { kind: Ev::Groan, x, y, h: high, n: Stuff::Ice as usize as f32 + 0.8, ..Default::default() });
        let at = V(x + l.dir.1 * off, y - l.dir.0 * off, high.larger(0.1));
        let spin = V(d.between(-0.4, 0.4), d.between(-0.4, 0.4), d.between(-1., 1.));
        let fell = self.block_falls(Figure::Pillar, at, 0., Stuff::Ice, |q| q.2 <= long && q.0.hypotenuse(q.1) <= 0.03 + wide * q.2 / long, V(vx, vy, 0.), spin);
        if let Some(p) = fell { self.shard_brittle(p, theirs); }
    }
}
