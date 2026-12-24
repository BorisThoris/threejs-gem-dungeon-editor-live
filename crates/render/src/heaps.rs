//! What lies in heaps (`gem_core::heaps`), as ground that rises: a slab for every cell of it, between corners that are as high as
//! the cells about them. `level.wgsl` paints them with what lies there, as it does the floor. The rules
//! have the same shape in `gem_core::mounds`.

use crate::level::{Slab, on_heap, solid};
use gem_core::World;
use gem_core::map::Floor;
use gem_core::places::Which;
use gem_core::tuning::heaps::HIGH;
use gem_core::tuning::wet::CELLS;
use gem_matter::GRAIN;
use gem_matter::bank::{lumpy, stands_up};
use std::collections::BTreeMap;

/// Seconds between looks, while something slides.
const LOOK: f32 = 0.08;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Two cells whose ground differs by more than this have a ledge between them, and each heap ends at it.
const LEDGE: f32 = 0.2;
/// Of what lies in lumps so many cells of ten have one that stands out of the heap, and a cell has to be so high for it.
const LUMPS: u32 = 6;
const BEARS: f32 = 2. * GRAIN;

#[derive(Default)]
pub struct Heaps {
    pub slabs: Vec<Slab>,
    /// How high each cell is heaped, and each corner between four of them; a corner goes by the cell south-east of it.
    cells: BTreeMap<(i32, i32), f32>, lumps: Vec<(i32, i32)>, corners: BTreeMap<(i32, i32), f32>,
    key: (Option<Which>, u32), since: f32,
}

impl Heaps {
    /// Whether they are other slabs than before.
    pub fn follow(&mut self, w: Option<&World>, biomes: &[u8], dt: f32) -> bool {
        self.since += dt;
        let key = (w.map(|w| w.floor.which()), w.map_or(0, |w| w.pools.rev));
        if key == self.key && (self.since < LOOK || self.cells.is_empty()) { return false; }
        (self.key, self.since) = (key, 0.);
        let was = std::mem::take(&mut self.cells);
        if let Some(w) = w { for c in w.pools.cells.iter().filter(|c| stands_up(c.stuff)) { self.cells.insert((c.at as i32 % w.pools.w, c.at as i32 / w.pools.w), c.deep * HIGH); } }
        let lumps = std::mem::take(&mut self.lumps);
        if let Some(w) = w { self.lumps.extend(w.pools.cells.iter().filter(|c| lumpy(c.stuff)).map(|c| (c.at as i32 % w.pools.w, c.at as i32 / w.pools.w))); }
        self.lumps.sort_unstable();
        if was == self.cells && lumps == self.lumps { return false; }
        self.slabs.clear();
        self.corners.clear();
        let Some(w) = w else { return true };
        for (x, y) in self.cells.keys() { for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let at = (x + a, y + b);
            if !self.corners.contains_key(&at) { let h = self.corner(&w.floor, at, ground(&w.floor, (*x, *y))); self.corners.insert(at, h); }
        } }
        for (x, y) in self.cells.keys() {
            let at = [(*x, *y), (x + 1, *y), (*x, y + 1), (x + 1, y + 1)];
            let g = ground(&w.floor, (*x, *y));
            let own = at.map(|c| self.corners[&c]);
            // On a slope each corner has its own ground.
            let foot = |k: usize| { let inside = |c: i32, own: i32| (c as f32 + if c == own { 0.02 } else { -0.02 }) / CELLS as f32; w.floor.bare_at(inside(at[k].0, *x), inside(at[k].1, *y)) };
            let tops = std::array::from_fn(|k| foot(k) + own[k]);
            let near = |c: (i32, i32), k: usize| self.corners.get(&c).copied().unwrap_or(if solid(&w.floor, c.0.div_euclid(CELLS), c.1.div_euclid(CELLS)) { own[k] } else { 0. });
            let falls = |dx: i32, dy: i32| std::array::from_fn(|k| (near((at[k].0 - dx, at[k].1 - dy), k) - near((at[k].0 + dx, at[k].1 + dy), k)) * CELLS as f32 / 2.);
            let biome = w.floor.idx((*x as f32 + 0.5) / CELLS as f32, (*y as f32 + 0.5) / CELLS as f32);
            self.slabs.push(on_heap([*x as f32 / CELLS as f32, *y as f32 / CELLS as f32], 1. / CELLS as f32, g, tops, [falls(1, 0), falls(0, 1)], biomes.get(biome).copied().unwrap_or(0)));
        }
        for k in 0..self.lumps.len() { self.lump(&w.floor, self.lumps[k], biomes); }
        true
    }
    /// A stone of its own that sticks out of a cell: a level top, and its sides down into the heap, always the same one in the same place.
    fn lump(&mut self, f: &Floor, (x, y): (i32, i32), biomes: &[u8]) {
        let r = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
        let r = (r ^ r >> 15).wrapping_mul(0x2c1b_3c6d);
        let r = r ^ r >> 13;
        let part = |from: u32, of: u32| (r >> from) % of;
        if part(0, 10) >= LUMPS || [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(a, b)| self.corners[&(x + a, y + b)] < BEARS) { return; }
        // Two or three grains from its middle to its rim, and one and a half to three high over the heap.
        let (wide, high) = ((2 + part(8, 2)) as f32 * GRAIN, (1.5 + part(12, 4) as f32 * 0.5) * GRAIN);
        let mid = [(x as f32 + 0.3 + part(16, 5) as f32 * 0.1) / CELLS as f32, (y as f32 + 0.3 + part(20, 5) as f32 * 0.1) / CELLS as f32];
        let g = ground(f, (x, y));
        let biome = biomes.get(f.idx((x as f32 + 0.5) / CELLS as f32, (y as f32 + 0.5) / CELLS as f32)).copied().unwrap_or(0);
        let lies = |x: f32, y: f32| f.bare_at(x, y) + self.over(x, y);
        let top = lies(mid[0], mid[1]) + high;
        // Its shoulders stand nearly as high as its top, so that it is a stone and not a spike, and its rim is under what lies there.
        let stands = |i: i32, j: i32| {
            let (px, py) = (mid[0] + i as f32 * wide / 2., mid[1] + j as f32 * wide / 2.);
            match i.abs().max(j.abs()) { 0 => top, 1 => top - (i.abs() + j.abs()) as f32 * 0.4 * GRAIN, _ => lies(px, py).min(top) - GRAIN }
        };
        let at: [[f32; 5]; 5] = std::array::from_fn(|i| std::array::from_fn(|j| stands(i as i32 - 2, j as i32 - 2)));
        for i in 0..4 { for j in 0..4 {
            let tops = [at[i][j], at[i + 1][j], at[i][j + 1], at[i + 1][j + 1]];
            let (east, south) = ((tops[0] + tops[2] - tops[1] - tops[3]) / wide, (tops[0] + tops[1] - tops[2] - tops[3]) / wide);
            self.slabs.push(on_heap([mid[0] + (i as f32 - 2.) * wide / 2., mid[1] + (j as f32 - 2.) * wide / 2.], wide / 2., g, tops, [[east; 4], [south; 4]], biome));
        } }
    }
    /// The middle of what the cells about it are, and the rim where one of them has none.
    fn corner(&self, f: &Floor, (x, y): (i32, i32), g: f32) -> f32 {
        let (mut sum, mut n) = (0., 0.);
        for c in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if solid(f, c.0.div_euclid(CELLS), c.1.div_euclid(CELLS)) { continue; }
            match self.cells.get(&c) { Some(h) if (ground(f, c) - g).abs() < LEDGE => { sum += h; n += 1.; } _ => return RIM }
        }
        if n == 0. { RIM } else { sum / n }
    }
    /// How much higher the ground is there for what is heaped on it.
    pub fn over(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * CELLS as f32, y * CELLS as f32);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        if !self.cells.contains_key(&(i, j)) { return 0.; }
        let (u, v) = (x - i as f32, y - j as f32);
        let h = |a: i32, b: i32| self.corners[&(i + a, j + b)];
        ((h(0, 0) * (1. - u) + h(1, 0) * u) * (1. - v) + (h(0, 1) * (1. - u) + h(1, 1) * u) * v).max(0.)
    }
}
fn ground(f: &Floor, (x, y): (i32, i32)) -> f32 { f.bare_at((x as f32 + 0.5) / CELLS as f32, (y as f32 + 0.5) / CELLS as f32) }

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;

    #[test]
    fn a_heap_rises_to_its_middle_and_ends_at_the_floor() {
        let mut w = World::lab(5);
        w.mobs.clear();
        for _ in 0..6 { w.lab_pour(Stuff::Sand, 9.5, 7.); }
        for _ in 0..240 { w.step(&Default::default()); }
        let mut h = Heaps::default();
        assert!(h.follow(Some(&w), &[], 1.) && !h.slabs.is_empty());
        assert!(!h.follow(Some(&w), &[], 1.), "nothing has moved");
        let (top, side) = (h.over(9.5, 7.), h.over(9.5, 7.5));
        assert!(top > 0.2 && top > side && side >= 0., "{top} {side}");
        assert_eq!(h.over(9.5, 11.), 0.);
        assert!(h.follow(None, &[], 1.) && h.slabs.is_empty(), "and it goes with its floor");
    }

    #[test]
    fn stones_stand_out_of_quicklime_and_not_out_of_sand() {
        let out = |s: Stuff| {
            let mut w = World::lab(5);
            w.mobs.clear();
            for _ in 0..6 { w.lab_pour(s, 9.5, 7.); }
            for _ in 0..240 { w.step(&Default::default()); }
            let mut h = Heaps::default();
            h.follow(Some(&w), &[], 1.);
            (h.slabs.len(), h.cells.len())
        };
        let ((sand, under), (lime, cells)) = (out(Stuff::Sand), out(Stuff::Quicklime));
        assert_eq!(sand, under);
        assert!(lime >= cells + 16 * 3, "{lime} pieces on {cells} cells");
    }
}
