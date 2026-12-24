//! What floors and roofs that were laid stone by stone look like, a texel for every grain: its colour out of its stuff and its lean out of
//! the heights about it, both as `paving` in core tells them. Nothing here is thought up. A tile has one cell of the page, a beam as
//! many side by side as it is long, and `fs` in level.wgsl reads them where a slab is marked `PAGED`.

use gem_core::map::Floor;
use gem_core::paving::{Bed, Grain, TILE};
use gem_matter::Stuff;
use gem_matter::lay::{self, Laid, Lies, Of};
use std::collections::{BTreeSet, HashMap};

/// With the kind in `meta[0]` of a slab: `pos[3]` says where on the page it is, see `Cell::code`.
pub(crate) const PAGED: u8 = 128;
/// Cells side by side: as many as every card has room for in one picture. And how many rows at the most, for the same reason.
pub const ACROSS: usize = 85;
pub const MOST: usize = 85;
pub(crate) const N: usize = TILE as usize;
pub const WIDE: usize = ACROSS * N;
/// How many ever smaller copies there are, itself among them: a cell of 24 goes down to one of 3.
pub const LEVELS: u32 = 4;

/// A place on the page: which cell, from which of its rows on, and whether it lies there turned, its length along the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Cell { pub cell: u32, pub row: u32, pub turned: bool }
impl Cell { pub fn code(self) -> f32 { (self.cell * 64 + self.row * 2 + self.turned as u32) as f32 } }

/// What a tile was when its stones were last looked at. As long as that is so of a whole room, they are the same.
#[derive(Clone, Copy, PartialEq, Default)]
struct Was { ground: f32, ceil: f32, open: bool, wall: bool, tile: u8 }

#[derive(Default)]
pub struct Pages { was: Vec<Was>, of: HashMap<(bool, i32, i32), u32>, beams: Vec<(usize, Bed, u32)>, /// How many cells are given away.
    given: usize, /// Colour, then lean and glow, row after row of cells.
    pub sides: [Vec<[u8; 4]>; 2], /// Which rows of cells the card does not have as they are.
    pub fresh: BTreeSet<usize> }

fn of(g: &Grain) -> Lies {
    let high = g.high as f32 / 4.;
    match g.of { Some((_, s)) => Lies { of: if s == Stuff::Wood { Of::Wood } else { Of::Stone }, high, tone: g.tone as f32 / 4. }, None => Lies { of: Of::Mortar, high, tone: -0.6 } }
}

impl Pages {
    pub fn rows(&self) -> usize { self.given.div_ceil(ACROSS) }
    /// Where the floor of a tile is on the page, or the roof over it. None: nobody laid any there.
    pub(crate) fn at(&self, roof: bool, x: i32, y: i32) -> Option<Cell> { self.of.get(&(roof, x, y)).map(|c| Cell { cell: *c, row: 0, turned: false }) }
    /// Every beam, and the first cell of it. Its rows there are one side of it from the top down, what is under it, and the other side.
    pub(crate) fn beams(&self) -> impl Iterator<Item = (&Bed, u32)> { self.beams.iter().map(|b| (&b.1, b.2)) }

    /// So many cells side by side, or none if the page is full.
    fn give(&mut self, n: usize) -> Option<u32> {
        if n > ACROSS { return None; }
        let first = if self.given % ACROSS + n > ACROSS { self.given.next_multiple_of(ACROSS) } else { self.given };
        if first + n > ACROSS * MOST { return None; }
        self.given = first + n;
        let all = self.rows() * WIDE * N;
        for s in &mut self.sides { if s.len() < all { s.resize(all, [0; 4]); } }
        Some(first as u32)
    }
    fn put(&mut self, cell: usize, (u, v): (usize, usize), g: &Laid) {
        let k = (cell / ACROSS * N + v) * WIDE + cell % ACROSS * N + u;
        let lean = |k: f32| ((k * 16.).round() * 8. + 128.).clamp(0., 255.) as u8;
        self.sides[0][k] = [g.rgb[0], g.rgb[1], g.rgb[2], 255];
        self.sides[1][k] = [lean(g.normal[0]), lean(g.normal[1]), 0, (g.glow * 15.).round() as u8 * 17];
    }

    /// Looks again at every room of which anything is not as it was. `new`: this is another floor.
    pub fn follow(&mut self, f: &Floor, new: bool) {
        let now: Vec<Was> = (0..f.tiles.len()).map(|i| Was { ground: f.ground[i], ceil: f.ceil[i], open: f.tiles[i].open(), wall: f.walls.at(i as i32 % f.w, i as i32 / f.w).is_some(), tile: f.tiles[i] as u8 }).collect();
        if new || now.len() != self.was.len() { *self = Pages { sides: std::mem::take(&mut self.sides), ..Default::default() }; }
        let first = self.was.is_empty();
        let rooms: BTreeSet<usize> = (0..now.len()).filter(|i| first || now[*i] != self.was[*i]).filter_map(|i| usize::try_from(f.room_at[i]).ok()).collect();
        self.was = now;
        if f.is_land() { return; }
        for r in rooms { for roof in [false, true] { self.room(f, r, roof); } }
    }

    fn room(&mut self, f: &Floor, r: usize, roof: bool) {
        let own = |x: i32, y: i32| f.room_at[(y * f.w + x) as usize] == r as i16;
        let m = &f.rooms[r];
        let (x0, y0, x1, y1) = ((m.x - 1).max(0), (m.y - 1).max(0), (m.x + m.w + 1).min(f.w), (m.y + m.h + 1).min(f.h));
        let (w, h) = ((x1 - x0) as usize * N, (y1 - y0) as usize * N);
        let mut all: Vec<Option<Lies>> = vec![None; w * h];
        let mut tiles = vec![];
        let mut beams: Vec<Bed> = vec![];
        for y in y0..y1 { for x in x0..x1 {
            if !own(x, y) { continue; }
            let page = if roof { f.overhead_seen(x, y) } else { f.flags_seen(x, y) };
            if page.is_empty() { self.of.remove(&(roof, x, y)); continue; }
            let (u, v) = ((x - x0) as usize * N, (y - y0) as usize * N);
            for (k, g) in page.iter().enumerate() { all[(v + k / N) * w + u + k % N] = Some(of(g)); }
            if roof { for b in f.overhead(x, y) { if b.beam && !beams.contains(&b) { beams.push(b); } } }
            tiles.push((x, y, u, v));
        } }
        for (x, y, u, v) in tiles {
            let Some(cell) = self.of.get(&(roof, x, y)).copied().or_else(|| self.give(1)) else { continue };
            self.of.insert((roof, x, y), cell);
            self.fresh.insert(cell as usize / ACROSS);
            for b in 0..N { for a in 0..N {
                let Some(g) = all[(v + b) * w + u + a] else { continue };
                // Up is north on a floor and on a roof.
                let near = |i: i32, j: i32| { let (p, q) = ((u + a) as i32 + i, (v + b) as i32 - j); if p < 0 || q < 0 || p >= w as i32 || q >= h as i32 { g.high } else { all[q as usize * w + p as usize].map_or(g.high, |n| n.high) } };
                self.put(cell as usize, (a, b), &lay::seen(g, near));
            } }
        }
        if !roof { return; }
        // What is still there keeps its place.
        self.beams.retain(|b| b.0 != r || beams.contains(&b.1));
        for b in beams { if !self.beams.iter().any(|o| o.0 == r && o.1 == b) { self.beam(r, b); } }
    }
    fn beam(&mut self, r: usize, b: Bed) {
        let size = [b.to[0] - b.from[0], b.to[1] - b.from[1]];
        let long = size[along(&b)];
        let Some(first) = self.give((long as usize).div_ceil(N)) else { return };
        self.beams.push((r, b, first));
        self.fresh.insert(first as usize / ACROSS);
        let (broad, deep) = (size[1 - along(&b)], b.thick);
        for u in 0..long { for v in 0..TILE {
            let (row, wide) = if v < deep { (v, deep) } else if v < deep + broad { (v - deep, broad) } else { ((v - deep - broad).min(deep - 1), deep) };
            let half = wide as f32 / 2.;
            let there = |i: i32, j: i32| lay::beam(b.from[along(&b)] + u + i, (row - j).clamp(0, wide - 1) as f32 + 0.5 - half, half, (b.id % 97) as i32 * 3 + (v >= deep) as i32 + (v >= deep + broad) as i32);
            self.put((first + u as u32 / TILE as u32) as usize, (u as usize % N, v as usize), &lay::seen(there(0, 0), |i, j| there(i, j).high));
        } }
    }
}
/// Which way a beam goes: 0 east and west, 1 north and south.
pub(crate) fn along(b: &Bed) -> usize { (b.to[1] - b.from[1] > b.to[0] - b.from[0]) as usize }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use gem_core::map::Options;

    #[test]
    fn the_shader_finds_a_cell_where_it_was_put() {
        let s = include_str!("shaders/level.wgsl");
        assert!(s.contains(&format!("const ACROSS: u32 = {ACROSS}u;")) && s.contains(&format!("(m.meta_.x & {PAGED}u) != 0u")));
        // Whatever the code is, a float has room for all of it.
        assert!(((ACROSS * MOST) as u32 * 64) < 1 << 24);
    }
    /// A room is looked at again when anything in it changes, and then it is as if it had been looked at for the first time.
    #[test]
    fn a_page_that_is_kept_up_is_as_a_new_one() {
        let mut f = Floor::generate(26, 3, Options::default());
        let mut kept = Level::default();
        kept.build(&f);
        let (x, y) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p| (-1..=1).all(|b| (-1..=1).all(|a| kept.pages.at(false, p.0 + a, p.1 + b).is_some()))).unwrap();
        kept.pages.fresh.clear();
        let i = (y * f.w + x) as usize;
        f.ground[i] -= 0.5;
        kept.pages.follow(&f, false);
        assert!(!kept.pages.fresh.is_empty() && kept.pages.fresh.len() < kept.pages.rows().max(2));
        let mut new = Pages::default();
        new.follow(&f, true);
        let cell = |p: &Pages, k: usize, c: Cell| -> Vec<[u8; 4]> { let c = c.cell as usize; (0..N * N).map(|i| p.sides[k][(c / ACROSS * N + i / N) * WIDE + c % ACROSS * N + i % N]).collect() };
        for y in 0..f.h { for x in 0..f.w { for roof in [false, true] {
            let (a, b) = (kept.pages.at(roof, x, y), new.at(roof, x, y));
            assert_eq!(a.is_some(), b.is_some(), "{roof} {x} {y}");
            if let (Some(a), Some(b)) = (a, b) { for k in 0..2 { assert!(cell(&kept.pages, k, a) == cell(&new, k, b), "{roof} {x} {y}"); } }
        } } }
    }
}
