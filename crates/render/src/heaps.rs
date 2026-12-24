//! What lies in heaps (`gem_core::heaps`), and what came off the walls and nobody has touched (`gem_core::crumbs`), as ground that
//! rises: between corners that are as high as the cells about them, in as few pieces as its slopes allow. One rule for both, so
//! that nothing about a heap is different when it is touched. `level.wgsl` paints them with what lies there, as it does the floor.
//! The rules have the same shape in `gem_core::mounds`.

use crate::level::{EARTH, FLOOR, Slab, lifts, solid};
use gem_core::World;
use gem_core::ether::Grain;
use gem_core::form::Form;
use gem_core::map::Floor;
use gem_core::places::Which;
use gem_core::tuning::heaps::HIGH;
use gem_core::tuning::wet::CELLS;
use gem_matter::GRAIN;
use gem_matter::bank::rests;
use std::collections::BTreeMap;

/// Seconds between looks, while something slides.
const LOOK: f32 = 0.08;
/// Its rim lies this far under the floor, in tiles, so that the two never lie in one plane.
const RIM: f32 = -0.012;
/// Two cells whose ground differs by more than this have a ledge between them, and each heap ends at it.
const LEDGE: f32 = 0.2;
/// Cells are laid as one piece where none of their corners is further than this from its face: a grain.
const EVEN: f32 = GRAIN;
const N: i32 = CELLS;

type Tops = [Option<[f32; 4]>; (N * N) as usize];

#[derive(Default)]
pub struct Heaps {
    pub slabs: Vec<Slab>, /// The bits on what nobody has touched.
    pub bits: Vec<Grain>,
    /// How high each cell is heaped, nothing for one that is not; and of those how high the ones nobody has touched are.
    cells: Vec<f32>, lies: Vec<f32>, wide: i32, high: i32,
    /// The pieces of each tile there is something on, by its number, and how high the corners of each of its cells are.
    tiles: BTreeMap<u32, (Vec<Slab>, Tops)>,
    on: Vec<u32>, key: (Option<Which>, u32), crumbs: (Option<Which>, u32, usize), since: f32,
}

/// One cell before it is laid: how high its corners stand, how far each is moved to reach the wall, and how steeply it falls there
/// to the east and to the south.
#[derive(Clone, Copy)]
struct Piece { own: [f32; 4], stands: [f32; 4], nudge: [[i8; 2]; 4], falls: [[f32; 4]; 2] }
/// What the four corners of a face make of a point of it.
fn between(c: [f32; 4], u: f32, v: f32) -> f32 { (c[0] * (1. - u) + c[1] * u) * (1. - v) + (c[2] * (1. - u) + c[3] * u) * v }
/// So many cells each way as one, from one of them on, if all of them are there and as good as in one face.
fn as_one(all: &[Option<Piece>; (N * N) as usize], x: i32, y: i32, w: i32, h: i32) -> Option<Piece> {
    let at = |a: i32, b: i32| all[(b * N + a) as usize];
    let mut one = at(x, y)?;
    for (k, (a, b)) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)].into_iter().enumerate() {
        let p = at(a, b)?;
        (one.stands[k], one.nudge[k]) = (p.stands[k], p.nudge[k]);
        for j in 0..2 { one.falls[j][k] = p.falls[j][k]; }
    }
    for b in 0..h { for a in 0..w {
        let p = at(x + a, y + b)?;
        for (k, (c, d)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            let (u, v) = ((a + c) as f32 / w as f32, (b + d) as f32 / h as f32);
            if (between(one.stands, u, v) - p.stands[k]).abs() > EVEN || [0, 1].iter().any(|j| (between(one.nudge.map(|n| n[*j] as f32), u, v) - p.nudge[k][*j] as f32).abs() > 1.) { return None; }
        }
    } }
    Some(one)
}

impl Heaps {
    /// Whether they are other slabs than before. Only the tiles on which something is different are laid anew.
    pub fn follow(&mut self, f: &Floor, w: Option<&World>, form: Option<&Form>, biomes: &[u8], dt: f32) -> bool {
        self.since += dt;
        let (key, crumbs) = ((Some(f.which()), w.map_or(0, |w| w.pools.rev)), (Some(f.which()), f.crumbs.rev, f.crumbs.lie.len()));
        let fresh = key.0 != self.key.0;
        if key == self.key && crumbs == self.crumbs && (self.since < LOOK || w.is_none_or(|w| w.pools.cells.is_empty())) { return false; }
        if fresh || crumbs != self.crumbs {
            if let Some(gone) = went(&mut self.on, f, fresh) {
                for t in &gone { for k in 0..N * N { self.lies[((*t as i32 / f.w * N + k / N) * self.wide + *t as i32 % f.w * N + k % N) as usize] = 0.; } }
                self.bits.retain(|g| !gone.contains(&(f.idx(g.x, g.y) as u32)));
            } else {
                (self.wide, self.high) = (f.w * N, f.h * N);
                self.lies.clear();
                self.lies.resize((self.wide * self.high) as usize, 0.);
                self.bits.clear();
                for s in &f.crumbs.lie {
                    for c in s.cells(f) { self.lies[c.at as usize] = c.deep * HIGH; }
                    self.bits.extend(s.bits(f));
                }
            }
        }
        (self.key, self.crumbs, self.since) = (key, crumbs, 0.);
        let mut now = self.lies.clone();
        if let Some(w) = w { for c in w.pools.cells.iter().filter(|c| rests(c.stuff).is_some()) { now[c.at as usize] = c.deep * HIGH; } }
        let was = std::mem::replace(&mut self.cells, now);
        if fresh { self.tiles.clear(); }
        // A cell has a say in the corners of those about it, and in how the light falls one further.
        let mut other = std::collections::BTreeSet::new();
        for (i, h) in self.cells.iter().enumerate() {
            if if fresh { *h == 0. } else { was[i] == *h } { continue; }
            let (x, y) = (i as i32 % self.wide, i as i32 / self.wide);
            for (a, b) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                let (x, y) = ((x + a).clamp(0, self.wide - 1) / N, (y + b).clamp(0, self.high - 1) / N);
                other.insert((y * f.w + x) as u32);
            }
        }
        if other.is_empty() && !fresh { return false; }
        for tile in other {
            let laid = self.lay(f, form, tile, biomes.get(tile as usize).copied().unwrap_or(0));
            if laid.0.is_empty() { self.tiles.remove(&tile); } else { self.tiles.insert(tile, laid); }
        }
        self.slabs.clear();
        self.slabs.extend(self.tiles.values().flat_map(|t| &t.0));
        true
    }
    /// The pieces of one tile.
    fn lay(&self, f: &Floor, form: Option<&Form>, tile: u32, biome: u8) -> (Vec<Slab>, Tops) {
        let (tx, ty) = (tile as i32 % f.w, tile as i32 / f.w);
        let mut all: [Option<Piece>; (N * N) as usize] = std::array::from_fn(|i| {
            let (x, y) = (tx * N + i as i32 % N, ty * N + i as i32 / N);
            self.at((x, y))?;
            let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            let g = ground(f, (x, y));
            let own = at.map(|c| self.corner(f, c, g));
            // On a slope each corner has its own ground.
            let foot = |k: usize| { let inside = |c: i32, own: i32| (c as f32 + if c == own { 0.02 } else { -0.02 }) / N as f32; f.bare_at(inside(at[k].0, x), inside(at[k].1, y)) };
            let stands: [f32; 4] = std::array::from_fn(|k| foot(k) + own[k]);
            // It reaches the wall where the wall is at that height.
            let nudge = form.map_or([[0; 2]; 4], |form| std::array::from_fn(|k| {
                let (u, v) = ((at[k].0 - tx * N) as f32 / N as f32, (at[k].1 - ty * N) as f32 / N as f32);
                let o = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| form.offset(tx + a, ty + b, stands[k]));
                [0, 1].map(|j| between(o.map(|o| o[j] as f32), u, v).round() as i8)
            }));
            let near = |c: (i32, i32), k: usize| if solid(f, c.0.div_euclid(N), c.1.div_euclid(N)) { own[k] } else { self.corner(f, c, g).max(0.) };
            let falls = |dx: i32, dy: i32| std::array::from_fn(|k| (near((at[k].0 - dx, at[k].1 - dy), k) - near((at[k].0 + dx, at[k].1 + dy), k)) * N as f32 / 2.);
            Some(Piece { own, stands, nudge, falls: [falls(1, 0), falls(0, 1)] })
        });
        let mut laid = vec![];
        let tops = all.map(|p| p.map(|p| p.own));
        if tops.iter().all(|p| p.is_none()) { return (laid, tops); }
        // The largest first, so that few of them are left over.
        for (w, h) in SIZES { for y in 0..=N - h { for x in 0..=N - w {
            let Some(p) = as_one(&all, x, y, w, h) else { continue };
            for b in 0..h { for a in 0..w { all[((y + b) * N + x + a) as usize] = None; } }
            let at = [tx as f32 + x as f32 / N as f32, ty as f32 + y as f32 / N as f32];
            let size = [w, h].map(|n| n as f32 / N as f32);
            let g = f.bare_at(at[0] + size[0] / 2., at[1] + size[1] / 2.);
            let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
            // Where it is too thin to hide what it lies on there is a floor under it, and out of doors that is earth.
            laid.push(Slab { pos: [at[0], at[1], g, g], size, meta: [FLOOR, biome | biome << 4, 0, if f.is_land() { EARTH } else { 0 }],
                // Never all level, or it would not be drawn from underneath.
                lift: lifts(g, p.stands).map(|l| l * 2 + if l == 0 { 2 } else { 0 }), lean: p.falls.map(|f| f.map(byte)), nudge: p.nudge, ..Default::default() });
        } } }
        (laid, tops)
    }
    fn at(&self, (x, y): (i32, i32)) -> Option<f32> { if x < 0 || y < 0 || x >= self.wide || y >= self.high { return None; } self.cells.get((y * self.wide + x) as usize).copied().filter(|h| *h > 0.) }
    /// The middle of what the cells about it are, and the rim where one of them has none.
    fn corner(&self, f: &Floor, (x, y): (i32, i32), g: f32) -> f32 {
        let (mut sum, mut n) = (0., 0.);
        for c in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if solid(f, c.0.div_euclid(N), c.1.div_euclid(N)) { continue; }
            match self.at(c) { Some(h) if (ground(f, c) - g).abs() < LEDGE => { sum += h; n += 1.; } _ => return RIM }
        }
        if n == 0. { RIM } else { sum / n }
    }
    /// How much higher the ground is there for what is heaped on it.
    pub fn over(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * N as f32, y * N as f32);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        if self.at((i, j)).is_none() { return 0.; }
        let Some((_, tops)) = self.tiles.get(&((j / N * (self.wide / N) + i / N) as u32)) else { return 0. };
        tops[(j % N * N + i % N) as usize].map_or(0., |own| between(own, x - i as f32, y - j as f32).max(0.))
    }
    /// Whether nobody has touched what lies there: the rules' feet know nothing of it.
    pub fn untouched(&self, x: f32, y: f32) -> bool { let (i, j) = ((x * N as f32) as i32, (y * N as f32) as i32); self.at((i, j)).is_some() && self.lies[(j * self.wide + i) as usize] > 0. }
}
/// Which tiles nobody had touched and now somebody has: nothing else ever happens to crumbs on the floor they are on. None if they
/// are others altogether. `on` has the tiles there were, and then those there are.
pub fn went(on: &mut Vec<u32>, f: &Floor, fresh: bool) -> Option<Vec<u32>> {
    let same = !fresh && f.crumbs.lie.iter().all(|s| on.binary_search(&s.tile).is_ok());
    let gone = same.then(|| on.iter().copied().filter(|t| f.crumbs.on(*t as usize).is_none()).collect());
    on.clear();
    on.extend(f.crumbs.lie.iter().map(|s| s.tile));
    gone
}
/// How many cells wide and high a piece may be.
const SIZES: [(i32, i32); 16] = [(4, 4), (3, 4), (4, 3), (3, 3), (2, 4), (4, 2), (2, 3), (3, 2), (2, 2), (1, 4), (4, 1), (1, 3), (3, 1), (1, 2), (2, 1), (1, 1)];
fn ground(f: &Floor, (x, y): (i32, i32)) -> f32 { f.bare_at((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32) }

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
        assert!(h.follow(&w.floor, Some(&w), None, &[], 1.) && !h.slabs.is_empty());
        assert!(!h.follow(&w.floor, Some(&w), None, &[], 1.), "nothing has moved");
        let (top, side) = (h.over(9.5, 7.), h.over(9.5, 7.5));
        assert!(top > 0.2 && top > side && side >= 0., "{top} {side}");
        assert_eq!(h.over(9.5, 11.), 0.);
        let other = Floor::generate(3, 1, Default::default());
        assert!(h.follow(&other, None, None, &[], 1.) && h.slabs.is_empty(), "and it goes with its floor");
    }

    #[test]
    fn what_came_off_the_walls_is_laid_in_few_pieces_and_in_the_same_ones_once_it_is_real() {
        let (mut cells, mut laid, mut grains) = (0, 0, 0);
        for (seed, depth) in (1..25).flat_map(|s| (1..4).map(move |d| (s, d))) {
            let mut w = World::lab_on(Floor::generate(seed, depth, Default::default()));
            w.mobs.clear();
            let (form, biomes) = (Form::of(&w.floor), vec![0; w.floor.tiles.len()]);
            let mut h = Heaps::default();
            assert!(h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.) && !h.follow(&w.floor, Some(&w), Some(&form), &biomes, 0.));
            (cells, laid) = (cells + h.cells.iter().filter(|h| **h > 0.).count(), laid + h.slabs.len());
            let (was, bits) = (h.slabs.clone(), h.bits.len());
            grains += bits;
            let s = w.floor.crumbs.lie[w.floor.crumbs.lie.len() / 2];
            let (x, y) = ((s.tile as i32 % w.floor.w) as f32 + 0.5, (s.tile as i32 / w.floor.w) as f32 + 0.5);
            assert!((0..16).any(|k| h.untouched(x - 0.4 + 0.25 * (k % 4) as f32, y - 0.4 + 0.25 * (k / 4) as f32)));
            w.lab_crumbs(x, y);
            h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            assert!(bytemuck::cast_slice::<_, u8>(&was) == bytemuck::cast_slice::<_, u8>(&h.slabs), "seed {seed}: it lies there as it lay");
            assert_eq!(bits - h.bits.len(), s.bits(&w.floor).len(), "seed {seed}: the grains have them now");
            assert!(!h.untouched(x, y));
            // Laid tile by tile it is as if it had been laid at once.
            w.pools.cells.iter_mut().filter(|c| rests(c.stuff).is_some()).for_each(|c| c.deep *= 0.5);
            h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            let mut again = Heaps::default();
            again.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            assert!(bytemuck::cast_slice::<_, u8>(&again.slabs) == bytemuck::cast_slice::<_, u8>(&h.slabs), "seed {seed}");
        }
        println!("{cells} cells in {laid} pieces, {} a floor, and {} grains on them", laid / 72, grains / 72);
        assert!(laid * 2 < cells, "{laid} of {cells}");
    }
}
