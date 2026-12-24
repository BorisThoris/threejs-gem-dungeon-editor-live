//! What lies under a roof's slabs, each in its true length: joists and beams of wood, and ribs of stone from boss to boss. `paving` says
//! where they are; here is what each of them bears, and which slabs come down when one is cut, burnt or knocked out.
//!
//! A slab lies on two of them, or on one and the wall, and needs both. A joist lies on the walls and on every beam under it: take a beam away, and
//! it has further to reach. Wood was cut to bear what it had to and some more; a rib is wedges leaning on each other, and stands while none is
//! missing. Pillars, and how the roof bends over them, are `frame`'s business. Nothing is kept until somebody touches one.

use crate::map::Floor;
use crate::paving::{Bed, Cut, TILE};
use crate::tuning::beams::MARGIN;
use gem_matter::Stuff;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub struct Spar { /// Of which side of the plan it goes along, over which line, and from where to where, in grains of the floor.
    pub along: usize, pub at: i32, pub from: i32, pub to: i32, pub of: Stuff, pub thick: i32,
    /// How much of its thinnest place is left, 0 to 1, and how hot it is, as a body keeps it for a grain.
    pub left: f32, pub heat: u8, pub gone: bool,
    /// What it lies on between its ends, by number, and where; and the tiles whose slabs lie on it.
    on: Vec<(usize, i32)>, pub bears: Vec<usize> }

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Beams { pub room: usize, pub spars: Vec<Spar>, /// Tiles whose slabs are down.
    down: Vec<usize> }

impl Beams {
    /// All there are over a room, as they were built. None where nobody laid a roof stone by stone.
    pub fn of(f: &Floor, room: usize) -> Beams {
        let own: Vec<(i32, i32)> = (0..f.w * f.h).filter(|i| f.room_at[*i as usize] == room as i16).map(|i| (i % f.w, i / f.w)).collect();
        let Some(lay) = own.iter().find_map(|p| f.laid(p.0, p.1, true)) else { return Beams { room, ..Default::default() } };
        let mut stones: BTreeMap<u32, Bed> = BTreeMap::new();
        for (x, y) in own { for b in lay.beds(x, y) { stones.insert(b.id, b); } }
        let mut spars: Vec<Spar> = vec![];
        for b in stones.values() {
            let Cut::Along(k) = b.cut else { continue };
            let k = k as usize;
            spars.push(Spar { along: k, at: (b.from[1 - k] + b.to[1 - k]) / 2, from: b.from[k], to: b.to[k], of: b.of, thick: b.thick, left: 1., heat: 0, gone: false, on: vec![], bears: vec![] });
        }
        // The wedges of a rib stand or fall together.
        spars.sort_by_key(|s| (s.along, s.at, s.from));
        spars.dedup_by(|b, a| { let one = (a.along, a.at, a.to, a.of, a.thick) == (b.along, b.at, b.from, b.of, b.thick); if one { a.to = b.to; } one });
        // What is deeper goes underneath and carries what crosses it.
        for i in 0..spars.len() {
            let s = &spars[i];
            let on = spars.iter().enumerate().filter(|(_, o)| o.along != s.along && o.thick > s.thick && o.at > s.from && o.at < s.to && s.at > o.from && s.at < o.to).map(|(k, o)| (k, o.at)).collect();
            spars[i].on = on;
        }
        let slabs = 1 - lay.across();
        for b in stones.values().filter(|b| b.cut == Cut::Flat) {
            let (lo, hi) = (b.from.map(|v| v.div_euclid(TILE)), b.to.map(|v| (v - 1).div_euclid(TILE)));
            for s in spars.iter_mut().filter(|s| s.along == slabs && (s.at == b.from[1 - slabs] || s.at == b.to[1 - slabs]) && s.from < b.to[slabs] && s.to > b.from[slabs]) {
                for y in lo[1]..=hi[1] { for x in lo[0]..=hi[0] { s.bears.push((y * f.w + x) as usize); } }
            }
        }
        for s in &mut spars { s.bears.sort_unstable(); s.bears.dedup(); }
        Beams { room, spars, down: vec![] }
    }
    /// Which one is over a place, the lowest first, with how far from its beginning that is.
    pub fn over(&self, u: i32, v: i32) -> Option<(usize, i32)> {
        let p = [u, v];
        self.spars.iter().enumerate().filter(|(_, s)| !s.gone && p[s.along] >= s.from && p[s.along] < s.to && (p[1 - s.along] - s.at).abs() <= crate::tuning::paving::BEAM.0 / 2).max_by_key(|(_, s)| s.thick).map(|(k, s)| (k, p[s.along] - s.from))
    }
    /// How far it has to reach at the most from one thing it lies on to the next: as built, or now.
    fn reach(&self, s: &Spar, now: bool) -> i32 {
        let mut ends: Vec<i32> = s.on.iter().filter(|o| !now || !self.spars[o.0].gone).map(|o| o.1).chain([s.from, s.to]).collect();
        ends.sort_unstable();
        ends.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0)
    }
    /// How much of what it bears is asked of it. Over 1 it goes. What bends does so by the square of how far it reaches, and bears by the square of how
    /// thick it is.
    pub fn share(&self, k: usize) -> f32 {
        let s = &self.spars[k];
        if s.gone { return 0.; }
        if s.left <= 0. { return f32::INFINITY; }
        let (hot, cold) = (s.of.holds(s.heat, 0), s.of.holds(0, 0));
        // Wedges are only pressed. Whoever takes one away has left nothing of the rib.
        if s.of != Stuff::Wood { return cold.0 / hot.0.max(1e-3) / s.left / MARGIN; }
        let further = self.reach(s, true) as f32 / self.reach(s, false).max(1) as f32;
        further * further / (s.left * s.left) * cold.1 / hot.1.max(1e-3) / MARGIN
    }
    /// What is asked too much goes, and then whatever that was too much for. Says which tiles have lost what their slabs lay on, each once.
    pub fn settles(&mut self) -> Vec<usize> {
        let mut falls = vec![];
        while let Some(k) = (0..self.spars.len()).find(|k| self.share(*k) > 1.) {
            self.spars[k].gone = true;
            for t in &self.spars[k].bears { if !self.down.contains(t) { self.down.push(*t); falls.push(*t); } }
        }
        falls.sort_unstable();
        falls
    }
}
