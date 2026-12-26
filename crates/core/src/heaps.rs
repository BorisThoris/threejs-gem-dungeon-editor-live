//! What pours and heaps: sand, gravel, earth. It lies in the same cells as what runs (`wet.rs`) and is poured and counted as that
//! is, but it does not look for the lowest place. It stays where it lies until its own side is steeper than it rests (`rests` in
//! the bank), and then only what is too much slides off, down to the next cell. So a heap is as wide as it is by its height
//! alone, it lies up against a wall, and where a floor breaks off it falls over the edge. Water at its foot changes how steeply
//! it rests (`slumps`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::flow::{Why, shuts};
use crate::heights::HEAD;
use crate::map::*;
use crate::state::*;
use crate::tuning::heaps::*;
use crate::tuning::wet::CELLS;
use crate::wet::Cell;
use gem_matter::Stuff;
use crate::sands::whole;
use crate::piles::high;
use gem_matter::bank::{crumbles, grip, grip_wet, rests};
use gem_matter::damp::wets;

/// So many times at the most everything is looked at that slides, before a floor begins.
const RESTS: usize = 600;

/// Whether it is all of one thin stuff, that a heap can push aside.
fn thin(c: &Cell) -> bool { wets(c.stuff) && c.under.is_none() }

impl Floor {
    /// What came through each torn wall before anything slid or someone furnished the room.
    pub fn torn_heaps(&self) -> Vec<crate::made::Lie> {
        let f = self;
        // A room set up by hand is swept.
        if f.plan.tiles.is_empty() { return vec![]; }
        let in_way: Vec<(f32, f32)> = f.doors.iter().flat_map(|d| d.tiles()).map(|(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
            .chain(f.things.iter().filter(|t| in_floor(t.kind) || matches!(t.kind, ThingKind::Slab | ThingKind::Snare | ThingKind::Plate | ThingKind::Scale | ThingKind::Stairs | ThingKind::Boards | ThingKind::Sluice | ThingKind::Lever)).map(|t| (t.x, t.y)))
            .chain((0..f.treads.len()).filter(|i| f.treads[*i] > 0).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5))).collect();
        let near = 0.5 / CELLS as f32;
        crate::form::torn(f).into_iter().filter_map(|t| {
            let (u, v) = [(near, 0.5), (0.5, near), (1. - near, 0.5), (0.5, 1. - near)][t.side];
            let (x, y) = (t.x as f32 + u, t.y as f32 + v);
            let clear = f.tile(x, y) == Tile::Floor && f.ceil_at(x, y) - f.bare_at(x, y) >= ROOF && in_way.iter().all(|p| (p.0 - x).hypotenuse(p.1 - y) > CLEAR);
            if !clear { return None; }
            // Sample the exposed plane, not the cell on the room floor where the grains land.
            // As with a pick, a sandstone yields sand and a coal seam yields coal.
            let (dx, dy) = [(-1, 0), (0, -1), (1, 0), (0, 1)][t.side];
            let stuff = if f.inside(t.x + dx, t.y + dy) {
                let [low, high] = crate::tuning::form::TORN;
                let z = f.bare_at(x, y) + (low + high) * 0.5;
                crumbles(f.rock_at(t.x as f32 + (dx + 1) as f32 * 0.5, t.y as f32 + (dy + 1) as f32 * 0.5, z))
            } else { None };
            Some(crate::made::Lie { stuff: stuff.unwrap_or(Stuff::Earth), x, y, much: COMES[!t.middle as usize], from: None })
        }).collect()
    }

    /// Whether a tile is there to be gone through: a doorway, or a passage.
    fn way(&self, i: usize) -> bool { self.door_at[i] >= 0 || self.room_at[i] < 0 }
    /// What lies under a broken roof or shares an edge with it is in reach of the collapse.
    pub(crate) fn collapse_reaches(&self, i: usize) -> bool {
        if self.beds.none() { return false; }
        let open = |t: usize| self.beds.open(t as i32 % self.w, t as i32 / self.w);
        open(i) || self.beside(i).any(open)
    }
    /// In an intact room heaps leave headroom on the way to each door. At a collapse the actual roof limits the heap.
    pub(crate) fn heaped_to(&self, x: f32, y: f32) -> f32 {
        let i = self.idx(x, y);
        if self.collapse_reaches(i) { return self.ceil[i]; }
        if self.way(i) { return self.ceil[i] - HEAD; }
        self.doors.iter().filter(|d| d.room as i16 == self.room_at[i] && !shuts(d)).map(|d| {
            let (wide, high) = if d.across { (1., d.wide as f32) } else { (d.wide as f32, 1.) };
            let off = |v: f32, from: f32, long: f32| (from - v).larger(v - from - long).larger(0.);
            self.ceil[(d.y * self.w + d.x) as usize] - HEAD + off(x, d.x as f32, wide).hypotenuse(off(y, d.y as f32, high)) * DOWN_TO
        }).fold(f32::MAX, Alike::smaller)
    }
}
impl World {
    /// How high the top of a cell is: its ground, and what is heaped on that.
    fn heap_top(&self, at: u32) -> f32 {
        let (x, y) = self.pools.spot(at);
        self.floor.bare_at(x, y) + self.pools.place(at).map(|i| self.pools.cells[i]).map_or(0., |c| high(&c))
    }
    /// How much of what heaps a cell has room for in all, in full cells: up to the roof or as high as leaves the ways open, and no higher than `TALL`.
    pub(crate) fn heap_room(&self, at: u32) -> f32 {
        let (x, y) = self.pools.spot(at);
        whole(((self.floor.ceil_at(x, y).smaller(self.floor.heaped_to(x, y)) - self.floor.bare_at(x, y)) / HIGH).clamp(0., TALL))
    }
    /// How high what is heaped at a point lies over the ground, in tiles.
    pub fn heaped(&self, x: f32, y: f32) -> f32 { self.pools.place(self.pools.cell(x, y)).map_or(0., |i| high(&self.pools.cells[i])) }

    /// The earth that has come through torn walls lies before them as a floor begins, and has long since come to rest.
    pub(crate) fn earth_came(&mut self) {
        let from = self.floor.torn_heaps();
        self.roots_lay(&from);
        if from.is_empty() { return; }
        for pile in from { self.pour_to(pile.stuff, pile.x, pile.y, pile.much, 1.); }
        self.heaps_rest();
    }
    /// Lets everything slide that will, before anybody sees it.
    pub(crate) fn heaps_rest(&mut self) {
        for _ in 0..RESTS {
            let lie: Vec<(u32, f32)> = self.pools.cells.iter().filter_map(|c| rests(c.stuff).map(|s| (c.at, s))).collect();
            if !lie.into_iter().fold(false, |more, (at, steep)| self.heap_slides(at, steep) || more) { break; }
        }
        self.mounds_lie();
    }

    /// Whether water is so near in a heap that it has crept in: along it, up to `CREEPS` cells.
    pub(crate) fn heap_soaked(&self, at: u32) -> bool { self.heap_wet(at, CREEPS, wets).is_some() }
    /// The nearest that `is` says yes to, along a heap and up to so many cells off: which, and where.
    pub(crate) fn heap_wet(&self, at: u32, reach: usize, is: impl Fn(Stuff) -> bool) -> Option<(Stuff, u32)> {
        (0..4).find_map(|d| {
            let mut to = at;
            for _ in 0..reach {
                let n = self.pools.beside(to, d)?;
                if self.floor.tiles[self.pools.tile_of(n)] == Tile::Water && is(Stuff::Water) { return Some((Stuff::Water, n)); }
                let s = self.pools.cells[self.pools.place(n)?].stuff;
                if is(s) { return Some((s, n)); }
                to = n;
            }
            None
        })
    }

    /// How well a foot holds at a point, by what lies there and whether that is wet through.
    pub(crate) fn grips(&self, x: f32, y: f32) -> f32 {
        let Some((s, _)) = self.pools.at(x, y) else { return if self.frozen_over(x, y) { grip(Stuff::Ice) } else { 1. - (1. - grip(Stuff::Ice)) * self.glaze_at(x, y) } };
        if grip_wet(s) < grip(s) && self.heap_soaked(self.pools.cell(x, y)) { grip_wet(s) } else { grip(s) }
    }

    /// How far that is from holding, beside oil: 0 where one stands fast.
    pub(crate) fn slides_at(&self, x: f32, y: f32) -> f32 { (1. - self.grips(x, y)) / (1. - grip(Stuff::Oil)) }

    /// What is too steep in one cell slides to the lowest beside it. Says whether there may be more.
    pub(crate) fn heap_slides(&mut self, at: u32, steep: f32) -> bool {
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return false };
        let top = self.heap_top(at);
        let open = |w: &World, n: u32| { let t = w.pools.tile_of(n); w.floor.tiles[t].open() && !w.pools.run.shut[t] };
        let full = |w: &World, n: u32| w.pools.place(n).map(|i| w.pools.cells[i]).is_some_and(|o| !thin(&o) && (rests(o.stuff).is_none() || o.on + o.deep > w.heap_room(n) - LEAST));
        // The next one that way. Where a doorway or a passage has as much in it as it may have, it runs on through that.
        let next = |d: usize| {
            let mut n = self.pools.beside(at, d)?;
            for far in 1..=THROUGH {
                if !open(self, n) { return None; }
                if !full(self, n) { return Some((self.heap_top(n) + self.crumbs_top(n), n, far)); }
                if !self.floor.way(self.pools.tile_of(n)) { return None; }
                n = self.pools.beside(n, d)?;
            }
            None
        };
        let steep = steep * self.root_binds(&c);
        let steps = |low: f32, far: i32| steep * self.sand_lies(&c, low - top + c.deep * HIGH) * far as f32 / CELLS as f32;
        // To where it goes down most steeply.
        let steeper = |a: &(f32, u32, i32), b: &(f32, u32, i32)| if a.2 == b.2 { a.0.against(&b.0) } else { ((a.0 - top) / a.2 as f32).against(&((b.0 - top) / b.2 as f32)) };
        let near = (0..4).filter_map(next).min_by(|a, b| steeper(a, b).then(a.1.cmp(&b.1)));
        let Some((low, n, far)) = near else { return false };
        let step = steps(low, far);
        // Half of what is too much, for the other side grows by as much as this one loses.
        let gives = whole((top - low - step) / (2. * HIGH)).smaller(c.deep);
        if gives < LEAST { return false; }
        let (x, y) = self.pools.spot(n);
        let got = if self.floor.tile(x, y) == Tile::Water { self.pools.run.went(c.stuff, gives, Why::Sunk); gives } else {
            // What is thin gives way to it, and runs on round it.
            let thin = self.pools.place(n).map(|i| self.pools.cells[i]).filter(thin);
            if let Some(o) = thin { self.pools.lift(n, o.deep); }
            let got = self.flow_enter(n, c.stuff, gives);
            if let Some(o) = thin { self.pools.run.came(o.stuff, o.deep); let left = self.flow_lay(o.stuff, x, y, o.deep, f32::MAX); self.pools.run.went(o.stuff, left, Why::Lost); }
            got
        };
        if got <= 0. { return false; }
        self.sand_moves(at, n, got / c.deep);
        self.pools.draw(at, false, got);
        // Whatever leant on it may follow.
        for d in 0..4 { if let Some(b) = self.pools.beside(at, d) && self.pools.place(b).is_some_and(|i| rests(self.pools.cells[i].stuff).is_some()) { self.pools.wake(b); } }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stands_fast_on_wet_clay() {
        for s in [Stuff::Clay, Stuff::Earth] {
            let mut w = World::lab(5);
            w.mobs.clear();
            w.pour(s, 9.5, 6.5, 12.);
            assert_eq!((w.grips(9.5, 6.5), w.slides_at(9.5, 6.5)), (1., 0.), "dry {s:?}");
            // Water stands all round the foot of it.
            for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; w.pour(Stuff::Water, 9.5 + a.cosine() * 0.8, 6.5 + a.sine() * 0.8, 6.); }
            let on: Vec<f32> = w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| w.pools.spot(c.at)).map(|p| w.grips(p.0, p.1)).collect();
            assert!(!on.is_empty() && on.iter().any(|g| *g < 1.) == (s == Stuff::Clay), "{s:?}: {on:?}");
        }
    }
}
