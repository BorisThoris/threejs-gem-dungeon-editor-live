//! Where every place lies in the one world, and what stands in any cell of it. The country is as it is; the first floor hangs by its way
//! in under the gate, and each other by its way in under the way out of the one above, as high as it can with ground left over every
//! ceiling. Nothing is turned, and no floor comes out otherwise than it would by itself.
//!
//! Three are asked, one after another: a floor, for what somebody built there or dug out; the country, for how high it is; and
//! `layers`, for all the rest. That is a sum of the seed, so nothing is kept of the ground, and a floor keeps only what is not it.
//!
//! Cells are a quarter of a tile each way. Places are counted from the country's corner, east, south and up. Asking changes nothing.

use gem_matter::same::Alike;
use crate::bond::{Plot, plots};
use crate::land::{Soil, YARD};
use crate::layers::{Layers, Lies};
use crate::map::{Floor, SOLID, Tile};
use crate::pieces::built_of;
use crate::places::PlaceId;
use crate::tuning::lie::*;
use std::borrow::Cow;

/// How a place lies: one of its tiles, the tile of the country over or under that, and how high its nought is, in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lie { by: (i32, i32), at: (i32, i32), pub nought: i32 }
crate::pack::pack!(Lie { by, at, nought });
impl Lie {
    /// The country itself.
    pub const LAND: Lie = Lie { by: (0, 0), at: (0, 0), nought: 0 };
    /// The country's tile over one of its own, which may be out beyond its edge.
    pub fn over(&self, x: i32, y: i32) -> (i32, i32) { (x - self.by.0 + self.at.0, y - self.by.1 + self.at.1) }
    /// And back.
    pub fn under(&self, x: i32, y: i32) -> (i32, i32) { (x - self.at.0 + self.by.0, y - self.at.1 + self.by.1) }
    /// Where a point of the place is in the world, in tiles; and back.
    pub fn world_of(&self, p: [f32; 3]) -> [f32; 3] { [p[0] + (self.at.0 - self.by.0) as f32, p[1] + (self.at.1 - self.by.1) as f32, p[2] + self.nought as f32 / CELLS as f32] }
    pub fn local_of(&self, p: [f32; 3]) -> [f32; 3] { [p[0] - (self.at.0 - self.by.0) as f32, p[1] - (self.at.1 - self.by.1) as f32, p[2] - self.nought as f32 / CELLS as f32] }
}

/// What stands in a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands { /// Nothing: the sky, or the air of a place.
    Air(PlaceId), /// Somebody built it: a wall, a deck, or a roof under the sky.
    Built(PlaceId), /// Nobody did. Where that is hollow there is a cavern.
    Ground(Lies) }
impl Stands {
    pub fn open(&self) -> bool { match self { Stands::Air(_) => true, Stands::Built(_) => false, Stands::Ground(l) => l.hollow } }
}
/// As much of a column as is the same all through, from `low` up to but not with `high`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Run { pub low: i32, pub high: i32, pub is: Stands }

/// The country and as many of the floors under it as somebody has, from the top.
pub struct Whole<'a> { layers: Layers, places: Vec<(Lie, &'a Floor)>, /// The walls of each. A floor that nobody has gone into yet does not know its own.
    walls: Vec<Cow<'a, [Plot]>> }
fn walls(f: &Floor) -> Cow<'_, [Plot]> { if f.walls.plots.len() == f.tiles.len() { Cow::Borrowed(&f.walls.plots) } else { Cow::Owned(plots(f)) } }

fn tile(p: (f32, f32)) -> (i32, i32) { (p.0.floor() as i32, p.1.floor() as i32) }
fn down(h: f32) -> i32 { (h * CELLS as f32).floor() as i32 }
fn up(h: f32) -> i32 { (h * CELLS as f32).ceil() as i32 }
/// The first cell whose middle is not under that.
fn cell(h: f32) -> i32 { (h * CELLS as f32 - 0.5).ceil() as i32 }
fn at(f: &Floor, x: i32, y: i32) -> Option<usize> { f.inside(x, y).then(|| (y * f.w + x) as usize) }
/// From how high to how high a tile of a floor is open, in its own cells.
fn air(f: &Floor, i: usize) -> Option<(i32, i32)> { f.tiles[i].open().then(|| (cell(f.ground[i]), cell(f.ceil[i]))) }
/// The top of what may be dug. How deep the lake and the sea are is said nowhere, so they count as deep as the lake can be.
fn top(land: &Floor, x: i32, y: i32, cells: fn(f32) -> i32) -> i32 {
    let Some(i) = at(land, x, y) else { return SEABED };
    match land.tiles[i] { Tile::Void => SEABED, Tile::Water => cells(land.ground[i]) - LAKE, _ => cells(land.ground[i]) }
}

impl<'a> Whole<'a> {
    /// Only the country, and the ground under it.
    pub fn new(seed: u32, land: &'a Floor) -> Whole<'a> { Whole { layers: Layers::new(seed), places: vec![(Lie::LAND, land)], walls: vec![walls(land)] } }
    /// One floor more, under all that are there.
    pub fn hang(&mut self, f: &'a Floor) -> Lie {
        let (over, last) = *self.places.last().expect("there is the country");
        let e = tile(last.exit);
        let gate = over.over(e.0, e.1);
        let at = if self.places.len() > 1 { gate } else { self.under_the_yard(f, gate) };
        let mut lie = Lie { by: tile(f.start), at, nought: 0 };
        lie.nought = self.hangs(f, &lie);
        self.places.push((lie, f));
        self.walls.push(walls(f));
        lie
    }
    pub fn places(&self) -> impl Iterator<Item = (PlaceId, Lie)> + '_ { self.places.iter().map(|p| (p.1.place, p.0)) }
    /// The first floor goes a step or two to the side if else there would be no room under the yard to fall into. The nearest that does.
    fn under_the_yard(&self, f: &Floor, gate: (i32, i32)) -> (i32, i32) {
        let mut all: Vec<(i32, i32)> = (-MOVES..=MOVES).flat_map(|b| (-MOVES..=MOVES).map(move |a| (a, b))).filter(|m| m.0 * m.0 + m.1 * m.1 <= MOVES * MOVES).collect();
        all.sort_by_key(|m| (m.0 * m.0 + m.1 * m.1, m.1, m.0));
        let dry = |m: &(i32, i32)| {
            let lie = Lie { by: tile(f.start), at: (gate.0 + m.0, gate.1 + m.1), nought: 0 };
            (YARD.1 + 1..YARD.1 + YARD.3 - 1).flat_map(|y| (YARD.0 + 1..YARD.0 + YARD.2 - 1).map(move |x| (x, y))).filter_map(|(x, y)| { let q = lie.under(x, y); at(f, q.0, q.1) })
                .filter(|i| f.tiles[*i] == Tile::Floor && f.flags[*i] & SOLID == 0 && f.room_at[*i] >= 0).count()
        };
        let m = all.iter().find(|m| dry(m) >= LANDS).copied().unwrap_or((0, 0));
        (gate.0 + m.0, gate.1 + m.1)
    }
    /// The highest it may lie, with `COVER` between it and whatever is over it.
    fn hangs(&self, f: &Floor, lie: &Lie) -> i32 {
        let mut high = i32::MAX;
        for y in 0..f.h { for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            if !f.tiles[i].open() { continue; }
            let (a, b) = lie.over(x, y);
            let mut low = top(self.places[0].1, a, b, down);
            for (l, o) in &self.places[1..] { let q = l.under(a, b); if let Some(i) = at(o, q.0, q.1).filter(|i| o.tiles[*i].open()) { low = low.smaller(l.nought + down(o.ground[i]) - if o.tiles[i] == Tile::Water { WATER } else { 0 }); } }
            high = high.smaller(low - COVER - up(f.ceil[i]));
        } }
        high
    }

    /// What stands in a cell of the world.
    pub fn stands(&self, x: i32, y: i32, z: i32) -> Stands {
        let (a, b) = (x.div_euclid(CELLS), y.div_euclid(CELLS));
        for ((l, f), walls) in self.places.iter().zip(&self.walls).skip(1) {
            let q = l.under(a, b);
            let Some(i) = at(f, q.0, q.1) else { continue };
            let h = z - l.nought;
            if air(f, i).is_some_and(|(lo, hi)| (lo..hi).contains(&h)) { return Stands::Air(f.place); }
            if built_of(&walls[i]).is_some_and(|(lo, hi)| (cell(lo)..cell(hi)).contains(&h)) { return Stands::Built(f.place); }
        }
        self.country(a, b, x, y, z)
    }
    fn country(&self, a: i32, b: i32, x: i32, y: i32, z: i32) -> Stands {
        let land = self.places[0].1;
        let sky = Stands::Air(land.place);
        let Some(i) = at(land, a, b) else { return if z < SEABED { Stands::Ground(self.layers.ground_of(x, y, z)) } else { sky } };
        let (tall, soil) = match land.tiles[i] {
            t if !t.open() && t != Tile::Void => (cell(land.ceil[i]), land.soil[i]),
            // Under a roof there is air, and over it again the hill, or whatever somebody laid there.
            t if t.open() && land.ceil[i] < land.over[i] => {
                if z >= cell(land.ground[i]) && z < cell(land.ceil[i]) || z >= cell(land.over[i]) { return sky; }
                (if z < cell(land.ground[i]) { top(land, a, b, cell) } else { cell(land.over[i]) }, land.soil[i])
            }
            _ => (top(land, a, b, cell), land.soil[i]),
        };
        if z >= tall { return sky; }
        // Whatever stands over the ground and is not rock was put there.
        if soil == Soil::Built && z >= cell(land.ground[i]) { return Stands::Built(land.place); }
        self.layers.under(x, y, z, tall * (64 / CELLS), soil).map_or(sky, Stands::Ground)
    }
    /// From the bottom up and without gaps.
    pub fn column(&self, x: i32, y: i32, low: i32, high: i32) -> Vec<Run> {
        let mut runs: Vec<Run> = vec![];
        for z in low..high {
            let is = self.stands(x, y, z);
            match runs.last_mut() { Some(r) if r.is == is => r.high = z + 1, _ => runs.push(Run { low: z, high: z + 1, is }) }
        }
        runs
    }
}
