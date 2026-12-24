//! What floors and roofs that were laid stone by stone look like, a texel for every grain: its colour out of its stuff and its lean out of
//! the heights about it, both as `paving` in core tells them. Nothing here is thought up. A room lies on the page as it lies on the
//! floor, a cell to a tile, so that a joint can be looked into from the next one; a beam has as many side by side as it is long. `fs` in
//! level.wgsl reads them where a slab is marked `PAGED`.

use gem_core::map::Floor;
use gem_core::paving::{Bed, Grain, TILE};
use gem_core::tuning::paving::JOINT;
use gem_matter::{GRAIN, Stuff};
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

/// What the ground's own height is written as, in quarters of a grain.
const LEVEL: f32 = 64.;

/// A place on the page: which cell, from which of its rows on, and whether it lies there turned, its length along the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Cell { pub cell: u32, pub row: u32, pub turned: bool }
impl Cell { pub fn code(self) -> f32 { (self.cell * 64 + self.row * 2 + self.turned as u32) as f32 } }

/// A part of the page: its first cell, from which tile on, and how many each way.
#[derive(Clone, Copy)]
struct Block { cell: usize, from: (i32, i32), size: (usize, usize) }

/// What a tile was when its stones were last looked at. As long as that is so of a whole room, they are the same.
#[derive(Clone, Copy, PartialEq, Default)]
struct Was { ground: f32, ceil: f32, open: bool, wall: bool, tile: u8 }

#[derive(Default)]
pub struct Pages { was: Vec<Was>, of: HashMap<(bool, i32, i32), u32>, /// Where the first tile of a room's floor and roof lies.
    rooms: HashMap<(bool, usize), Block>, beams: Vec<(usize, Bed, u32)>, /// How many rows of cells are in use.
    rows: usize, /// What is given away in blocks: the row of cells they begin in, how far along they are, and how many rows they take.
    shelf: (usize, usize, usize), /// Colour, then lean and glow, row after row of cells.
    pub sides: [Vec<[u8; 4]>; 2], /// Which rows of cells the card does not have as they are.
    pub fresh: BTreeSet<usize> }

fn of(g: &Grain) -> Lies {
    let high = g.high as f32 / 4.;
    match g.of { Some((_, s)) => Lies { of: if s == Stuff::Wood { Of::Wood } else { Of::Stone }, high, tone: g.tone as f32 / 4. }, None => Lies { of: Of::Mortar, high, tone: -0.6 } }
}

impl Pages {
    pub fn rows(&self) -> usize { self.rows }
    /// Where the floor of a tile is on the page, or the roof over it. None: nobody laid any there.
    pub(crate) fn at(&self, roof: bool, x: i32, y: i32) -> Option<Cell> { self.of.get(&(roof, x, y)).map(|c| Cell { cell: *c, row: 0, turned: false }) }
    /// Every beam, and the first cell of it. Its rows there are one side of it from the top down, what is under it, and the other side.
    pub(crate) fn beams(&self) -> impl Iterator<Item = (&Bed, u32)> { self.beams.iter().map(|b| (&b.1, b.2)) }

    /// So many cells side by side and so many rows of them, or none if the page is full.
    fn give(&mut self, w: usize, h: usize) -> Option<usize> {
        if w > ACROSS { return None; }
        let (mut row, mut along, mut tall) = self.shelf;
        if along + w > ACROSS || h > tall && along > 0 { (row, along, tall) = (row + tall, 0, 0); }
        tall = tall.max(h);
        if row + tall > MOST { return None; }
        self.shelf = (row, along + w, tall);
        self.rows = row + tall;
        let all = self.rows * WIDE * N;
        for s in &mut self.sides { if s.len() < all { s.resize(all, [0; 4]); } }
        Some(row * ACROSS + along)
    }
    fn put(&mut self, cell: usize, (u, v): (usize, usize), g: &Laid) {
        let k = (cell / ACROSS * N + v) * WIDE + cell % ACROSS * N + u;
        let lean = |k: f32| ((k * 16.).round() * 8. + 128.).clamp(0., 255.) as u8;
        self.sides[0][k] = [g.rgb[0], g.rgb[1], g.rgb[2], 255];
        self.sides[1][k] = [lean(g.normal[0]), lean(g.normal[1]), (g.out / GRAIN * 4. + LEVEL).round().clamp(0., 255.) as u8, (g.glow * 15.).round() as u8 * 17];
    }

    /// Looks again at every room of which anything is not as it was. `new`: this is another floor.
    pub fn follow(&mut self, f: &Floor, new: bool) {
        let now: Vec<Was> = (0..f.tiles.len()).map(|i| Was { ground: f.ground[i], ceil: f.ceil[i], open: f.tiles[i].open(), wall: f.walls.at(i as i32 % f.w, i as i32 / f.w).is_some(), tile: f.tiles[i] as u8 }).collect();
        if new || now.len() != self.was.len() { *self = Pages { sides: std::mem::take(&mut self.sides), ..Default::default() }; }
        let first = self.was.is_empty();
        let rooms: BTreeSet<usize> = (0..now.len()).filter(|i| first || now[*i] != self.was[*i]).filter_map(|i| usize::try_from(f.room_at[i]).ok()).collect();
        self.was = now;
        if f.is_land() { return; }
        // The tallest first, for they lie side by side in rows; and what is long and thin after all of them.
        let mut rooms: Vec<usize> = rooms.into_iter().collect();
        rooms.sort_by_key(|r| (-f.rooms[*r].h, *r));
        for roof in [false, true] { for r in &rooms { self.room(f, *r, roof); } }
        for r in rooms { self.held(f, r); }
    }

    fn room(&mut self, f: &Floor, r: usize, roof: bool) {
        let own = |x: i32, y: i32| f.room_at[(y * f.w + x) as usize] == r as i16;
        let m = &f.rooms[r];
        let (x0, y0, x1, y1) = ((m.x - 1).max(0), (m.y - 1).max(0), (m.x + m.w + 1).min(f.w), (m.y + m.h + 1).min(f.h));
        let (w, h) = ((x1 - x0) as usize * N, (y1 - y0) as usize * N);
        let mut all: Vec<Option<Lies>> = vec![None; w * h];
        let mut tiles = vec![];
        for y in y0..y1 { for x in x0..x1 {
            if !own(x, y) { continue; }
            let page = if roof { f.overhead_seen(x, y) } else { f.flags_seen(x, y) };
            if page.is_empty() { self.of.remove(&(roof, x, y)); continue; }
            let (u, v) = ((x - x0) as usize * N, (y - y0) as usize * N);
            for (k, g) in page.iter().enumerate() { all[(v + k / N) * w + u + k % N] = Some(of(g)); }
            tiles.push((x, y));
        } }
        if tiles.is_empty() { return; }
        // No larger than what was laid there; and where it was before, if there is room for it.
        let least = tiles.iter().fold((i32::MAX, i32::MAX), |a, t: &(i32, i32)| (a.0.min(t.0), a.1.min(t.1)));
        let most = tiles.iter().fold((0, 0), |a, t| (a.0.max(t.0 + 1), a.1.max(t.1 + 1)));
        let was = self.rooms.get(&(roof, r)).copied().filter(|b| least.0 >= b.from.0 && least.1 >= b.from.1 && most.0 <= b.from.0 + b.size.0 as i32 && most.1 <= b.from.1 + b.size.1 as i32);
        let size = ((most.0 - least.0) as usize, (most.1 - least.1) as usize);
        let Some(block) = was.or_else(|| self.give(size.0, size.1).map(|cell| Block { cell, from: least, size })) else { return };
        self.rooms.insert((roof, r), block);
        for (x, y) in tiles { self.of.insert((roof, x, y), (block.cell + (y - block.from.1) as usize * ACROSS + (x - block.from.0) as usize) as u32); }
        self.fresh.extend((0..block.size.1).map(|k| block.cell / ACROSS + k));
        // Where nobody laid any it is as deep as a joint, for the smaller copies take in what is beside them.
        let none = of(&Grain { high: -JOINT as i8, tone: 0, of: None });
        const ROUND: i32 = 5;
        const NONE: f32 = f32::MIN;
        let wide = w as i32 + 2 * ROUND;
        let mut high = vec![NONE; (wide * (h as i32 + 2 * ROUND)) as usize];
        for (k, g) in all.iter().enumerate() { if let Some(g) = g { high[(k / w + ROUND as usize) * wide as usize + k % w + ROUND as usize] = g.high; } }
        let empty = lay::seen(none, |_, _| none.high);
        let (left, top) = ((block.from.0 - x0) as usize * N, (block.from.1 - y0) as usize * N);
        for (b, a) in (0..block.size.1 * N).flat_map(|b| (0..block.size.0 * N).map(move |a| (b, a))) {
            let (u, v, cell) = (left + a, top + b, block.cell + b / N * ACROSS + a / N);
            let Some(g) = all[v * w + u] else { self.put(cell, (a % N, b % N), &empty); continue };
            // Up is north on a floor and on a roof. What is not there changes nothing.
            let near = |i: i32, j: i32| { let k = high[((v as i32 + ROUND - j) * wide + u as i32 + ROUND + i) as usize]; if k == NONE { g.high } else { k } };
            self.put(cell, (a % N, b % N), &lay::seen(g, near));
        }
    }
    /// The beams under the roof of a room. What is still there keeps its place.
    fn held(&mut self, f: &Floor, r: usize) {
        let m = &f.rooms[r];
        let mut beams: Vec<Bed> = vec![];
        for y in m.y..m.y + m.h { for x in m.x..m.x + m.w { if self.of.contains_key(&(true, x, y)) { for b in f.overhead(x, y) { if b.beam && !beams.contains(&b) { beams.push(b); } } } } }
        self.beams.retain(|b| b.0 != r || beams.contains(&b.1));
        for b in beams { if !self.beams.iter().any(|o| o.0 == r && o.1 == b) { self.beam(r, b); } }
    }
    fn beam(&mut self, r: usize, b: Bed) {
        let size = [b.to[0] - b.from[0], b.to[1] - b.from[1]];
        let long = size[along(&b)];
        let Some(first) = self.give((long as usize).div_ceil(N), 1).map(|c| c as u32) else { return };
        self.beams.push((r, b, first));
        self.fresh.insert(first as usize / ACROSS);
        let (broad, deep) = (size[1 - along(&b)], b.thick);
        let log = log(broad, deep, b.id % TREES);
        for (k, g) in log.iter().enumerate() {
            // It goes round after so many grains, and lies there from where it does in the world.
            let (v, from) = (k / lay::ROUND as usize, (k as i32 % lay::ROUND - b.from[along(&b)]).rem_euclid(lay::ROUND));
            for u in (from..long).step_by(lay::ROUND as usize) { self.put(first as usize + u as usize / N, (u as usize % N, v), g); }
        }
    }
}
/// Of how many trees all beams were cut.
const TREES: u32 = 8;
/// A beam out of one of them, `lay::ROUND` grains long, each of its three faces by itself: a side, what is under it, and the other side, which goes on to the end of the cell.
fn log(broad: i32, deep: i32, tree: u32) -> std::sync::Arc<Vec<Laid>> {
    static ALL: std::sync::Mutex<Vec<((i32, i32, u32), std::sync::Arc<Vec<Laid>>)>> = std::sync::Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = all.iter().find(|l| l.0 == (broad, deep, tree)) { return l.1.clone(); }
    let mut out = vec![];
    for (n, (wide, rows)) in [(deep, deep), (broad, broad), (deep, TILE - deep - broad)].into_iter().enumerate() {
        let half = wide as f32 / 2.;
        let face: Vec<Lies> = (0..wide * lay::ROUND).map(|k| lay::beam(k % lay::ROUND, (k / lay::ROUND) as f32 + 0.5 - half, half, tree as i32 * 3 + n as i32)).collect();
        let at = |u: i32, v: i32| face[(v.clamp(0, wide - 1) * lay::ROUND + u.rem_euclid(lay::ROUND)) as usize];
        for v in 0..rows { let v = v.min(wide - 1); for u in 0..lay::ROUND { out.push(lay::seen(at(u, v), |i, j| at(u + i, v - j).high)); } }
    }
    let l = std::sync::Arc::new(out);
    all.push(((broad, deep, tree), l.clone()));
    l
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
