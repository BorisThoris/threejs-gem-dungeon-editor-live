//! Water in what heaps (`heaps.rs`). A heap holds so much of it between its grains (`Soaks::holds` in the bank), and how full it
//! is of it says how steeply it rests. Dry sand runs off at a gentle slope, damp sand stands, and sand that is full of water up to
//! its top lies nearly level and lets a stone go down in it. Frozen it stays as it is.
//!
//! The water in a cell stands from the ground up, as high as there is enough of it. It goes to where it stands lower beside it, or
//! runs out at the foot of the heap, and a little always stays and has to dry. It comes from above, where some is poured on, or
//! from below, where there is a well. It is counted in the same books as all other water.

use gem_matter::same::Alike;
use crate::flow::Why;
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::heaps::{HIGH, UNITS};
use crate::tuning::sands::*;
use crate::wet::{Cell, Pools};
use gem_matter::Stuff;
use gem_matter::bank::{drowns, rests, slumps};

/// So much of what heaps, in whole units and never more than was asked for.
pub(crate) fn whole(much: f32) -> f32 { (much * UNITS).floor() / UNITS }
/// How much water it takes to fill what lies in a cell. Nothing goes into what does not heap.
pub fn holds(c: &Cell) -> f32 { if rests(c.stuff).is_some() { c.deep * c.stuff.soaks().holds } else { 0. } }
/// How full of water it is, 0 to 1.
pub fn full(c: &Cell) -> f32 { if c.wet > 0. { (c.wet / holds(c).larger(1e-6)).smaller(1.) } else { 0. } }
/// How high the water in it stands over its ground, in tiles.
fn stands(c: &Cell) -> f32 { full(c) * c.deep * HIGH }
/// How high it bears nothing any more: up to the water that is free to run, and a little over that. Nothing, where all the water
/// there is only makes it damp.
fn drowned(c: &Cell) -> f32 { let free = (full(c) - KEEPS) / (1. - KEEPS); if free > FREE { (stands(c) + FRINGE).smaller(c.deep * HIGH) } else { 0. } }

impl Pools {
    /// How much of what heaps lies in a cell.
    pub(crate) fn heaped_in(&self, at: u32) -> f32 { self.place(at).filter(|i| *i >= self.runs).map_or(0., |i| self.cells[i].on + self.cells[i].deep) }
    /// Whether water has got into anything that heaps.
    pub(crate) fn soaked(&self) -> bool { self.cells[self.runs..].iter().any(|c| c.wet > 0.) }
    /// How many cells have something in them that heaps.
    pub(crate) fn heaps(&self) -> usize { self.cells.len() - self.runs }
    fn beat(&self) -> usize { self.run.beat as usize }
    pub(crate) fn of_heap(&self, at: u32) -> bool { self.place(at).is_some_and(|i| i >= self.runs) }
}

impl World {
    /// How steeply it rests with the water that is in it, of how it does dry, against a neighbour that is so much higher than its
    /// own ground. What stands over that is held by what lies under it, and that by nothing where it is drowned.
    pub(crate) fn sand_lies(&self, c: &Cell, low: f32) -> f32 {
        let (wet, damp) = (full(c), slumps(c.stuff));
        // What stands at its foot creeps in, and makes it damp and no more.
        let by = if self.heap_soaked(c.at) { damp } else if damp > 1. { 1. + (damp - 1.) * (wet / DAMP).smaller(1.) } else { 1. - (1. - damp) * wet };
        if wet < DAMP { return by; }
        let (x, y) = self.pools.spot(c.at);
        if self.sky_air(x, y) < 0. { return by.larger(1.) * FROZEN; }
        let deep = drowned(c);
        if deep <= 0. { return by; }
        by + (drowns(c.stuff).smaller(by) - by) * ((deep - low) / FRINGE).clamp(0., 1.)
    }
    /// As much water as there is room for goes in between the grains. Says how much that was.
    pub(crate) fn sand_drinks(&mut self, at: u32, much: f32) -> f32 {
        let Some(c) = self.pools.place(at).map(|i| &mut self.pools.cells[i]) else { return 0. };
        let n = (holds(c) - c.wet).smaller(much).larger(0.);
        if n > 0. { c.wet += n; self.pools.wake(at); }
        n
    }
    /// A share of what lies in one cell has gone to another, and takes its water with it.
    pub(crate) fn sand_moves(&mut self, from: u32, to: u32, share: f32) {
        let Some(c) = self.pools.place(from).map(|i| &mut self.pools.cells[i]).filter(|c| c.wet > 0.) else { return };
        let n = if share >= 1. { c.wet } else { c.wet * share };
        c.wet -= n;
        // Into standing water it goes with the sand.
        let left = n - self.sand_drinks(to, n);
        self.pools.run.went(Stuff::Water, left, Why::Sunk);
    }
    /// The water in one cell goes to where it stands lower. Says whether any did.
    pub(crate) fn sand_seeps(&mut self, at: u32) -> bool {
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| c.wet > 0.) else { return false };
        let ground = |w: &World, n: u32| { let (x, y) = w.pools.spot(n); w.floor.bare_at(x, y) };
        let (holds, passes, up) = (c.stuff.soaks().holds, c.stuff.soaks().passes, ground(self, at) + c.on * HIGH + stands(&c));
        let mut left = c.wet - KEEPS * self::holds(&c);
        let mut went = false;
        for d in 0..4 {
            if left < LEAST { break; }
            let Some(n) = self.pools.beside(at, d) else { continue };
            let t = self.pools.tile_of(n);
            if !self.floor.tiles[t].open() || self.pools.run.shut[t] { continue; }
            let there = self.pools.place(n).map(|i| self.pools.cells[i]);
            let (heap, water) = (there.filter(|o| rests(o.stuff).is_some()), self.floor.tiles[t] == Tile::Water);
            let low = ground(self, n) + match (heap, there) { (Some(o), _) => o.on * HIGH + stands(&o), (_, Some(o)) => o.deep * HIGH + SEEPS, _ => SEEPS };
            let gives = ((up - low) / HIGH * holds * passes * 0.25).smaller(left);
            if gives < LEAST { continue; }
            let got = if heap.is_some() { self.sand_drinks(n, gives) } else if water { self.pools.run.went(Stuff::Water, gives, Why::Sunk); gives } else { let (x, y) = self.pools.spot(n); gives - self.flow_lay(Stuff::Water, x, y, gives, f32::MAX) };
            if got <= 0. { continue; }
            let i = self.pools.place(at).expect("nothing has been taken from it");
            self.pools.cells[i].wet = (self.pools.cells[i].wet - got).larger(0.);
            (left, went) = (left - got, true);
        }
        // Whoever stands higher has somewhere to go now.
        if went { for d in 0..4 { if let Some(b) = self.pools.beside(at, d) && self.pools.of_heap(b) { self.pools.wake(b); } } }
        went
    }
    /// A few of the heaped cells a step dry, and what is wet looks about it again.
    pub(crate) fn sands_dry(&mut self) {
        self.sands_well();
        self.heaps_turn();
        let (runs, all) = (self.pools.runs, self.pools.cells.len() - self.pools.runs);
        let n = all.smaller(DRIES);
        for _ in 0..n {
            let i = runs + self.pools.dries % all;
            self.pools.dries = i - runs + 1;
            let c = &mut self.pools.cells[i];
            if c.wet > 0. {
                let gone = (c.stuff.soaks().dries * holds(c) * DT * all as f32 / n as f32).smaller(c.wet);
                let gone = if c.wet - gone < 1e-5 { c.wet } else { gone };
                c.wet -= gone;
                self.pools.run.went(Stuff::Water, gone, Why::Dried);
            }
            let at = self.pools.cells[i].at;
            self.pools.wake(at);
        }
    }
    /// What heaps and changes by heat or by what wets it, as clay and quicklime do, is looked at sixteen times as seldom as the
    /// step, however much of it there is: it warns before it burns, and nobody may miss that.
    fn heaps_turn(&mut self) {
        let mut known: Option<(Stuff, bool)> = None;
        for i in (self.pools.runs + self.pools.beat() % TURNS..self.pools.cells.len()).step_by(TURNS) {
            let Some(c) = self.pools.cells.get(i).copied() else { break };
            let turns = match known { Some((s, is)) if s == c.stuff => is, _ => c.stuff.row().warmth.bakes.is_some() || crate::slake::slakes(c.stuff) };
            known = Some((c.stuff, turns));
            if !turns { continue; }
            let (x, y) = self.pools.spot(c.at);
            if (!self.floor.made.is_empty() || !self.secrets.scenes.is_empty()) && self.kept(x, y) { continue; }
            let secs = TURNS as f32 * DT;
            if c.stuff.row().warmth.bakes.is_some() { self.bakes(i, secs); }
            if let Some(i) = self.pools.place(c.at) { self.slakes(i, secs); }
        }
    }
    /// What wells up goes into what is heaped over it, and where nothing is it runs out on the floor.
    fn sands_well(&mut self) {
        for k in 0..self.pools.wells.len() {
            let (at, much) = self.pools.wells[k];
            let much = much * DT;
            // Where the sand is full up to its top the rest stays down in the ground.
            let (x, y) = self.pools.spot(at);
            let came = if self.pools.of_heap(at) { self.sand_drinks(at, much) } else { much - self.flow_lay(Stuff::Water, x, y, much, f32::MAX) };
            self.pools.run.came(Stuff::Water, came);
        }
    }
    /// Water begins to well up there, so many full cells of it in a second.
    pub fn lab_spring(&mut self, x: f32, y: f32, much: f32) { let at = self.pools.cell(x, y); self.pools.wells.push((at, much)); }
    /// The floor of so many tiles goes down by so much, for something to be poured into.
    pub fn lab_pit(&mut self, x: i32, y: i32, wide: i32, far: i32, deep: f32) { for j in y..y + far { for i in x..x + wide { let k = self.floor.idx(i as f32, j as f32); if self.floor.tiles[k] == Tile::Floor { self.floor.ground[k] -= deep; } } } self.sim.dirty = true; self.flow_turns(); }
    /// How deep something of that stuff goes down there: what is lighter than the sand lies on it. Sand that is only wet holds
    /// what is in it already, so deep, where it is.
    pub(crate) fn sucks(&self, s: Stuff, x: f32, y: f32, is: f32) -> f32 {
        if self.pools.runs == self.pools.cells.len() || s.weighs() <= Stuff::Sand.weighs() { return 0.; }
        let quick = self.quick(x, y);
        if quick > 0. || is <= 0. { return quick; }
        self.pools.place(self.pools.cell(x, y)).map(|i| &self.pools.cells[i]).filter(|c| c.stuff == Stuff::Sand && c.wet > 0.).map_or(0., |c| is.smaller(c.deep * HIGH))
    }
    /// How deep a foot or a stone goes down at a point, in tiles: 0 where the ground bears it.
    pub fn quick(&self, x: f32, y: f32) -> f32 {
        if self.pools.runs == self.pools.cells.len() { return 0.; }
        self.pools.place(self.pools.cell(x, y)).map(|i| &self.pools.cells[i]).filter(|c| c.stuff == Stuff::Sand && c.wet > 0. && c.deep * HIGH >= LIES && c.deep * HIGH - stands(c) <= CRUST).map_or(0., |c| c.deep * HIGH - FLOOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_of_a_wet_heap_holds_no_more_than_it_can() {
        let goes: [(&str, fn(&mut Pools, u32)); 3] = [
            ("kicked", |p, at| { p.lift(at, 0.75); }),
            ("run off", |p, at| { p.draw(at, false, 0.75); p.run.went(p.cells[p.place(at).unwrap()].stuff, 0.75, Why::Lost); }),
            ("something else laid there", |p, at| p.lay(at, Stuff::Slag, 0.1, 900.)),
        ];
        for s in Stuff::ALL.into_iter().filter(|s| rests(*s).is_some()) { for (how, goes) in goes {
            let mut w = World::lab(5);
            let at = w.pools.cell(9.5, 6.5);
            w.pools.lay(at, s, 1., gem_matter::bank::AIR);
            let drunk = w.sand_drinks(at, 9.);
            w.pools.run.came(Stuff::Water, drunk);
            goes(&mut w.pools, at);
            w.pools.audit().unwrap_or_else(|e| panic!("{s:?}, {how}: {e}"));
            for of in [s, Stuff::Water] { assert!(w.pools.over(of).abs() < 1e-5, "{s:?}, {how}: {} of {of:?} over", w.pools.over(of)); }
        } }
    }
}
