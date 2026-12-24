//! What lies in heaps (`gem_core::heaps`), as ground that rises: a slab for every cell of it, between corners that are as high as
//! the cells about them. `level.wgsl` paints them with what lies there, as it does the floor. Whatever stands on a heap is
//! drawn on it, by `over`; the rules have its feet on the floor.

use crate::level::{Slab, on_heap, solid};
use gem_core::World;
use gem_core::map::Floor;
use gem_core::tuning::heaps::HIGH;
use gem_core::tuning::wet::CELLS;
use gem_matter::bank::rests;
use std::collections::BTreeMap;

/// Seconds between looks, while something slides.
const LOOK: f32 = 0.08;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Two cells whose ground differs by more than this have a ledge between them, and each heap ends at it.
const LEDGE: f32 = 0.2;

#[derive(Default)]
pub struct Heaps {
    pub slabs: Vec<Slab>,
    /// How high each cell is heaped, and each corner between four of them; a corner goes by the cell south-east of it.
    cells: BTreeMap<(i32, i32), f32>, corners: BTreeMap<(i32, i32), f32>,
    key: (u32, u32, u32), since: f32,
}

impl Heaps {
    /// Whether they are other slabs than before.
    pub fn follow(&mut self, w: Option<&World>, biomes: &[u8], dt: f32) -> bool {
        self.since += dt;
        let key = w.map_or((0, 0, 0), |w| (w.floor.seed, w.depth, w.pools.rev));
        if key == self.key && (self.since < LOOK || self.cells.is_empty()) { return false; }
        (self.key, self.since) = (key, 0.);
        let was = std::mem::take(&mut self.cells);
        if let Some(w) = w { for c in w.pools.cells.iter().filter(|c| rests(c.stuff).is_some()) { self.cells.insert((c.at as i32 % w.pools.w, c.at as i32 / w.pools.w), c.deep * HIGH); } }
        if was == self.cells { return false; }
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
            let foot = |k: usize| { let inside = |c: i32, own: i32| (c as f32 + if c == own { 0.02 } else { -0.02 }) / CELLS as f32; w.floor.ground_at(inside(at[k].0, *x), inside(at[k].1, *y)) };
            let tops = std::array::from_fn(|k| foot(k) + own[k]);
            let near = |c: (i32, i32), k: usize| self.corners.get(&c).copied().unwrap_or(if solid(&w.floor, c.0.div_euclid(CELLS), c.1.div_euclid(CELLS)) { own[k] } else { 0. });
            let falls = |dx: i32, dy: i32| std::array::from_fn(|k| (near((at[k].0 - dx, at[k].1 - dy), k) - near((at[k].0 + dx, at[k].1 + dy), k)) * CELLS as f32 / 2.);
            let biome = w.floor.idx((*x as f32 + 0.5) / CELLS as f32, (*y as f32 + 0.5) / CELLS as f32);
            self.slabs.push(on_heap([*x as f32 / CELLS as f32, *y as f32 / CELLS as f32], 1. / CELLS as f32, g, tops, [falls(1, 0), falls(0, 1)], biomes.get(biome).copied().unwrap_or(0)));
        }
        true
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
fn ground(f: &Floor, (x, y): (i32, i32)) -> f32 { f.ground_at((x as f32 + 0.5) / CELLS as f32, (y as f32 + 0.5) / CELLS as f32) }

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
}
