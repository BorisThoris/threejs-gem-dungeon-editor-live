//! What pours and heaps: sand, gravel, earth. It lies in the same cells as what runs (`wet.rs`) and is poured and counted as that
//! is, but it does not look for the lowest place. It stays where it lies until its own side is steeper than it rests (`rests` in
//! the bank), and then only what is too much slides off, down to the next cell. So a heap is as wide as it is by its height
//! alone, it lies up against a wall, and where a floor breaks off it falls over the edge. Water at its foot changes how steeply
//! it rests (`slumps`).

use crate::flow::Why;
use crate::map::*;
use crate::state::*;
use crate::tuning::heaps::*;
use crate::tuning::wet::CELLS;
use crate::wet::Cell;
use gem_matter::bank::{rests, slumps};
use gem_matter::damp::wets;

/// Whether it is all of one thin stuff, that a heap can push aside.
fn thin(c: &Cell) -> bool { wets(c.stuff) && c.under.is_none() }

impl World {
    /// How high the top of a cell is: its ground, and what is heaped on that.
    fn heap_top(&self, at: u32) -> f32 {
        let (x, y) = self.pools.spot(at);
        self.floor.ground_at(x, y) + self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| rests(c.stuff).is_some()).map_or(0., |c| c.deep * HIGH)
    }
    /// How high what is heaped at a point lies over the ground, in tiles.
    pub fn heaped(&self, x: f32, y: f32) -> f32 { self.pools.at(x, y).filter(|p| rests(p.0).is_some()).map_or(0., |p| p.1 * HIGH) }

    /// Whether water is so near in a heap that it has crept in: along it, up to `CREEPS` cells.
    fn heap_soaked(&self, at: u32) -> bool {
        (0..4).any(|d| {
            let mut to = at;
            for _ in 0..CREEPS {
                let Some(n) = self.pools.beside(to, d) else { return false };
                if self.floor.tiles[self.pools.tile_of(n)] == Tile::Water { return true; }
                let Some(i) = self.pools.place(n) else { return false };
                if wets(self.pools.cells[i].stuff) { return true; }
                to = n;
            }
            false
        })
    }

    /// What is too steep in one cell slides to the lowest beside it. Says whether there may be more.
    pub(crate) fn heap_slides(&mut self, at: u32, steep: f32) -> bool {
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return false };
        let wet = self.heap_soaked(at);
        let (top, step) = (self.heap_top(at), steep * if wet { slumps(c.stuff) } else { 1. } / CELLS as f32);
        let open = |w: &World, n: u32| { let t = w.pools.tile_of(n); w.floor.tiles[t].open() && !w.pools.run.shut[t] };
        let full = |w: &World, n: u32| w.pools.place(n).map(|i| w.pools.cells[i]).is_some_and(|o| !thin(&o) && (o.stuff != c.stuff || o.deep > 1. - LEAST));
        let down = (0..4).filter_map(|d| self.pools.beside(at, d)).filter(|n| open(self, *n) && !full(self, *n)).map(|n| (self.heap_top(n), n)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((low, n)) = down else { return false };
        // Half of what is too much, for the other side grows by as much as this one loses.
        let gives = ((top - low - step) / (2. * HIGH)).min(c.deep);
        if gives < LEAST { return false; }
        let (x, y) = self.pools.spot(n);
        let got = if self.floor.tile(x, y) == Tile::Water { self.pools.run.went(c.stuff, gives, Why::Sunk); gives } else {
            // What is thin gives way to it, and runs on round it.
            let thin = self.pools.place(n).map(|i| self.pools.cells[i]).filter(thin);
            if let Some(o) = thin { self.pools.lift(n, o.deep); }
            let got = self.flow_enter(n, c.stuff, gives);
            if let Some(o) = thin { self.pour(o.stuff, x, y, o.deep); }
            got
        };
        if got <= 0. { return false; }
        self.pools.draw(at, false, got);
        // Whatever leant on it may follow.
        for d in 0..4 { if let Some(b) = self.pools.beside(at, d) && self.pools.place(b).is_some_and(|i| rests(self.pools.cells[i].stuff).is_some()) { self.pools.wake(b); } }
        true
    }
}
