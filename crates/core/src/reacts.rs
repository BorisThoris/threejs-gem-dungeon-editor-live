//! What two stuffs do costs one of them. Here is what is paid for it, wherever they meet: on a creature, on bars, on a trap or on what the
//! player is made of; what becomes of a loose grain by what it falls into or lies in, and of a heap or bare rock that a pool eats. Which
//! stuffs do what is in the bank and its laws, and how walls are eaten is in `masonry`, at the same price.

use gem_matter::same::Alike;
use gem_matter::{GRAIN, Meet, Stuff, bank::{ALIGHT, SEARING, brittle, degrees, eats, rests, sears}, meet};
use crate::blame::Spark;
use crate::bond::TILE;
use crate::crumbs::BIT;
use crate::ether::Grain;
use crate::flow::Why;
use crate::map::{SOLID, STEP};
use crate::state::*;
use crate::tuning::{DT, heaps::HIGH, masonry::{BITES, BURNS_EVERY, DISSOLVES, LAYERS, LAYER_EVERY}, wet::CELLS};

/// What one grain costs whatever eats it, in full cells of a pool. It is the same for a grain of a wall and for one of a guard's plates.
pub const A_GRAIN: f32 = BITES / (DISSOLVES * BURNS_EVERY as f32 * DT * (TILE * TILE * TILE) as f32);
/// The same for a heap: how much of what eats it goes for as much of the heap.
pub(crate) const A_HEAP: f32 = A_GRAIN / BIT;
/// How many grains at the most a pool takes on one beat out of what lies against one side of one of its cells: as many as out of a wall.
const A_SIDE: f32 = BITES / A_GRAIN / CELLS as f32;
/// How far the ground in a tile may lie from where a step up is too high, in tiles. The sums do not come out even.
const EVEN: f32 = 0.001;

impl World {
    /// Something that eats is about to take so many grains. Says how many of them what lies on that tile can still pay for, and takes that
    /// out of it. What is too little for the next grain is spent as well.
    pub(crate) fn acid_bites(&mut self, x: f32, y: f32, by: Stuff, grains: usize) -> usize {
        if grains == 0 { return 0; }
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        let pays = (self.pools.on(tx, ty, |s| s == by) / A_GRAIN) as usize;
        // `drain` writes it into the books.
        self.pools.drain(tx, ty, if pays < grains { f32::MAX } else { A_GRAIN * grains as f32 }, |s| s == by);
        pays.smaller(grains)
    }

    /// A loose grain has come down on what lies there, or lies in it: the two do what the bank says. It is eaten, or cooled at once, or it
    /// lights or melts what is under it. Says whether it is gone.
    pub(crate) fn grain_meets(&mut self, g: &mut Grain) -> bool {
        // What rises lies under the roof, and nothing is spilt there.
        if g.stuff.rises() { return false; }
        let (x, y) = (g.x, g.y);
        // What somebody may still want is let be: ether that has a worth, and splinters.
        let spare = g.spare();
        if spare {
            let sour = self.pools.place(self.pools.cell(x, y)).and_then(|i| self.pools.cells[i].bare(&|s| eats(s, g.stuff)));
            // It has to reach as high as the grain lies.
            if let Some((by, ..)) = sour.filter(|s| s.1 > g.h.larger(0.)) && self.acid_bites(x, y, by, 1) > 0 {
                self.came(by, g.stuff, x, y);
                // Dust is too little to leave anything.
                if g.stays() && let Some((into, share)) = g.stuff.kin().eaten { self.pour(into, x, y, BIT * share); }
                return true;
            }
        }
        // What is molten lights what burns, as a fire does.
        if g.heat <= 0.8 && let Some((hot, _)) = self.pools.at(x, y) && sears(hot) && meet(g.stuff, hot) == Some((Meet::Light, true)) {
            g.heat = 1.;
            self.came(g.stuff, hot, x, y);
            return false;
        }
        let heat = (g.heat * 255.) as u8;
        if degrees(heat.smaller(ALIGHT)) <= Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX) { return false; }
        let Some(bath) = self.bath_at(x, y) else { if heat >= SEARING { self.touch_off(x, y, Spark::Stray); } return false; };
        g.heat = 0.;
        self.hiss(x, y, 0.);
        // What cannot give goes to pieces, as a hot blade or a plate goes brittle. The crumbs of it wait until there is a bed for them. Dust
        // that falls into standing water is gone in it either way.
        if spare && brittle(g.stuff) && meet(g.stuff, bath) == Some((Meet::Temper, true)) && (g.stays() || !self.wades(x, y))
            && let Some(into) = crate::crumbs::settles_as(g.stuff) {
            self.came(g.stuff, bath, x, y);
            g.stuff = into;
            *g = g.rubble();
        }
        false
    }

    /// What eats takes a heap grain by grain where it lies against it, and bare rock layer by layer where it lies on it.
    pub(crate) fn pools_bite(&mut self) {
        if !self.sim.beat.is_multiple_of(BURNS_EVERY) || self.pools.runs == 0 { return; }
        let mut eats = [false; Stuff::ALL.len()];
        for &(s, _, how) in gem_matter::trial::meetings() { if how == Meet::Eat { eats[s as usize] = true; } }
        let mut wet: Vec<_> = self.pools.cells[..self.pools.runs].iter().filter(|c| eats[c.stuff as usize] || c.under.is_some_and(|u| eats[u.0 as usize])).map(|c| c.at).collect();
        wet.sort_unstable();
        let mut tiles = vec![];
        for at in wet {
            let (x, y) = self.pools.spot(at);
            // What was laid out for somebody to find is as it was until they come.
            if (!self.floor.made.is_empty() || !self.secrets.scenes.is_empty()) && self.kept(x, y) { continue; }
            for d in 0..4 { if let Some(to) = self.pools.beside(at, d) { self.heap_eaten(at, to); } }
            tiles.push(self.pools.tile_of(at));
        }
        if !self.sim.beat.is_multiple_of(BURNS_EVERY * LAYER_EVERY) { return; }
        tiles.sort_unstable();
        tiles.dedup();
        for tile in tiles { self.rock_eaten(tile); }
    }
    /// What lies in one cell eats of what is heaped in the one beside it.
    fn heap_eaten(&mut self, at: u32, to: u32) {
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return };
        let Some(h) = self.pools.place(to).map(|i| self.pools.cells[i]).filter(|h| rests(h.stuff).is_some()) else { return };
        if self.floor.courtyard_ward_tile(self.pools.tile_of(to)) { return; }
        let ground = |w: &World, n: u32| { let (x, y) = w.pools.spot(n); w.floor.bare_at(x, y) };
        let low = ground(self, at);
        let Some((below, foot, s, deep)) = [(true, low, c.under), (false, low + c.under.map_or(0., |u| u.1 / CELLS as f32), Some((c.stuff, c.deep)))].into_iter()
            .find_map(|(below, foot, l)| l.filter(|l| eats(l.0, h.stuff)).map(|l| (below, foot, l.0, l.1))) else { return };
        // It has to touch what lies on top there: what is beneath that does nothing.
        let under = ground(self, to) + h.on * HIGH;
        if foot >= under + h.deep * HIGH || foot + deep / CELLS as f32 <= under { return; }
        let n = (h.deep / BIT).ceil().smaller(deep / A_GRAIN).smaller(A_SIDE).floor();
        if n < 1. { return; }
        // A heap is counted in whole units.
        let (much, spent) = (crate::sands::whole(n * BIT).smaller(h.deep), n * A_GRAIN);
        // What is left of it lies under the rest, or comes to light with the last of that.
        if let Some((into, share)) = h.stuff.kin().eaten { self.pools.sifts(to, into, crate::sands::whole(much * share)); }
        self.pools.draw(to, false, much);
        self.pools.draw(at, below, spent);
        self.pools.run.went(h.stuff, much, Why::Used);
        self.pools.run.went(s, spent, Why::Used);
        // Whatever leant on it may follow, and what lay against it may run on.
        for d in 0..4 { if let Some(b) = self.pools.beside(to, d) && self.pools.place(b).is_some() { self.pools.wake(b); } }
        let (x, y) = self.pools.spot(to);
        self.came(s, h.stuff, x, y);
        self.steam(x, y);
    }
    /// What lies on bare rock and eats it takes a layer of grains off the whole tile, if there is enough of it. Only where one may dig,
    /// where nothing stands, and never so deep that somebody could not step out again: no way opens by it.
    fn rock_eaten(&mut self, tile: usize) {
        let f = &self.floor;
        if !f.bare(tile) || f.excavated(tile) || f.floor_hole(tile) || f.lining_at(tile).is_some() || f.flags[tile] & SOLID != 0 || self.built_to_stay(tile) { return; }
        if f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile) || f.opened.iter().filter(|i| **i == tile).count() >= LAYERS { return; }
        if f.beside(tile).any(|j| f.tiles[j].open() && f.ground[j] - f.ground[tile] > STEP - GRAIN + EVEN) { return; }
        let (tx, ty) = (tile as i32 % f.w, tile as i32 / f.w);
        let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
        let of = f.rock_at(x, y, f.bare_at(x, y) - GRAIN / 2.);
        // The lowest layer is the one that touches it.
        let on: Vec<_> = self.pools.tile(tx, ty).filter_map(|at| {
            let c = &self.pools.cells[self.pools.place(at)?];
            let (s, deep) = c.under.unwrap_or((c.stuff, c.deep));
            eats(s, of).then_some((at, c.under.is_some(), s, deep))
        }).collect();
        let mut owed = A_GRAIN * (TILE * TILE) as f32;
        if on.iter().map(|l| l.3).sum::<f32>() < owed { return; }
        for (at, below, s, deep) in on {
            if owed <= 0. { break; }
            let spent = deep.smaller(owed);
            owed -= spent;
            self.pools.draw(at, below, spent);
            self.pools.run.went(s, spent, Why::Used);
            self.came(s, of, x, y);
        }
        self.floor.sink(tile, GRAIN);
        self.sim.dirty = true;
        self.steam(x, y);
    }
}
