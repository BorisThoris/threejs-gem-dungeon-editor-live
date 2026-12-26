//! What lies in heaps (`gem_core::heaps`), and what came off the walls and nobody has touched (`gem_core::crumbs`), as ground that
//! rises: between corners that are as high as the cells about them, in as few pieces as its slopes allow. One rule for both, so
//! that nothing about a heap is different when it is touched. `level.wgsl` paints them with what lies there, as it does the floor.
//! The rules have the same shape in `gem_core::mounds`.

use crate::level::{EARTH, FLOOR, Slab, lifts, solid};
use gem_core::World;
use gem_core::ether::Grain;
use gem_core::form::Form;
use gem_core::map::Floor;
use gem_core::mounds::{About, corner};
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
/// Of what lies in lumps so many cells of ten have one that stands out of the heap, and a cell has to be so high for it.
const LUMPS: u32 = 6;
const BEARS: f32 = 2. * GRAIN;
/// Cells are laid as one piece where none of their corners is further than this from its face: a grain.
const EVEN: f32 = GRAIN;
/// Along its edges it may be off by less than anybody sees, or there would be a slit wherever a large piece meets small ones.
const MEETS: f32 = GRAIN / 12.;
/// What lies no higher than this has the floor close under it, and that is all a slit would show.
const THIN: f32 = 3. * GRAIN;
const N: i32 = CELLS;

type Tops = [Option<[f32; 4]>; (N * N) as usize];

#[derive(Default)]
pub struct Heaps {
    pub slabs: Vec<Slab>, /// The bits on what nobody has touched.
    pub bits: Vec<Grain>,
    /// How high each cell is heaped, nothing for one that is not; and of those how high the ones nobody has touched are.
    cells: Vec<f32>, lies: Vec<f32>, wide: i32, high: i32,
    /// The pieces of each tile there is something on, by its number, and how high the corners of each of its cells are.
    tiles: BTreeMap<u32, (Vec<Slab>, Tops)>, /// Cells of what lies in lumps.
    lumps: Vec<(i32, i32)>,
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
            let slack = if p.own[k] > THIN && (u % 1. == 0. || v % 1. == 0.) { MEETS } else { EVEN };
            if (between(one.stands, u, v) - p.stands[k]).abs() > slack || [0, 1].iter().any(|j| (between(one.nudge.map(|n| n[*j] as f32), u, v) - p.nudge[k][*j] as f32).abs() > 1.) { return None; }
        }
    } }
    Some(one)
}

/// What lies about one tile, each thing asked once: how high every cell is heaped and how high the ground is under it, for so many
/// cells round it as have a say in how it looks.
struct About { from: (i32, i32), cells: [Lies; (ACROSS * ACROSS) as usize], /// The corners between them, and for which ground that was.
    corners: [(f32, f32); (ACROSS * ACROSS) as usize] }
#[derive(Clone, Copy)]
enum Lies { Rock, Nothing, Heap(f32, f32) }
const ROUND: i32 = 2;
const ACROSS: i32 = N + 2 * ROUND;
impl About {
    fn of(h: &Heaps, f: &Floor, (tx, ty): (i32, i32)) -> About {
        let from = (tx * N - ROUND, ty * N - ROUND);
        let rock: [bool; 9] = std::array::from_fn(|i| solid(f, tx + i as i32 % 3 - 1, ty + i as i32 / 3 - 1));
        let cells = std::array::from_fn(|i| {
            let (a, b) = (i as i32 % ACROSS, i as i32 / ACROSS);
            let beside = |c: i32| (c - ROUND).div_euclid(N) + 1;
            if rock[(beside(b) * 3 + beside(a)) as usize] { return Lies::Rock; }
            let c = (from.0 + a, from.1 + b);
            h.at(c).map_or(Lies::Nothing, |h| Lies::Heap(h, ground(f, c)))
        });
        About { from, cells, corners: [(f32::NAN, 0.); (ACROSS * ACROSS) as usize] }
    }
    fn i(&self, (x, y): (i32, i32)) -> usize { ((y - self.from.1) * ACROSS + x - self.from.0) as usize }
    fn rock(&self, c: (i32, i32)) -> bool { matches!(self.cells[self.i(c)], Lies::Rock) }
    /// `Heaps::corner`.
    fn corner(&mut self, c: (i32, i32), g: f32) -> f32 {
        let i = self.i(c);
        if self.corners[i].0 != g { self.corners[i] = (g, middle([(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|d| self.cells[self.i((c.0 + d.0, c.1 + d.1))]), g)); }
        self.corners[i].1
    }
}
/// The middle of what the cells about a corner are, and the rim where one of them has none.
fn middle(about: [Lies; 4], g: f32) -> f32 {
    let (mut sum, mut n) = (0., 0.);
    for c in about { match c { Lies::Rock => {} Lies::Heap(h, on) if (on - g).abs() < LEDGE => { sum += h; n += 1.; } _ => return RIM } }
    if n == 0. { RIM } else { sum / n }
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
                    let (cells, bits) = s.both(f);
                    for c in cells { self.lies[c.at as usize] = c.deep * HIGH; }
                    self.bits.extend(bits);
                }
            }
        }
        (self.key, self.crumbs, self.since) = (key, crumbs, 0.);
        let mut now = self.lies.clone();
        if let Some(w) = w { for c in w.pools.cells.iter().filter(|c| stands_up(c.stuff)) { now[c.at as usize] = gem_core::piles::high(c); } }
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
        let mut lumps: Vec<(i32, i32)> = w.map_or(vec![], |w| w.pools.cells.iter().filter(|c| lumpy(c.stuff)).map(|c| (c.at as i32 % self.wide, c.at as i32 / self.wide)).collect());
        lumps.sort_unstable();
        for c in lumps.iter().filter(|c| self.lumps.binary_search(c).is_err()).chain(self.lumps.iter().filter(|c| !fresh && lumps.binary_search(c).is_err())) { other.insert((c.1 / N * f.w + c.0 / N) as u32); }
        self.lumps = lumps;
        if other.is_empty() && !fresh { return false; }
        for &tile in &other {
            let laid = self.lay(f, form, tile, biomes.get(tile as usize).copied().unwrap_or(0));
            if laid.0.is_empty() { self.tiles.remove(&tile); } else { self.tiles.insert(tile, laid); }
        }
        // A stone lies in what is round it, so that has to be there.
        for c in &self.lumps {
            let tile = (c.1 / N * f.w + c.0 / N) as u32;
            if !other.contains(&tile) { continue; }
            let own = self.lump(f, *c, biomes.get(tile as usize).copied().unwrap_or(0));
            if let Some(t) = self.tiles.get_mut(&tile) { t.0.extend(own); }
        }
        self.slabs.clear();
        self.slabs.extend(self.tiles.values().flat_map(|t| &t.0));
        true
    }
    /// The pieces of one tile.
    fn lay(&self, f: &Floor, form: Option<&Form>, tile: u32, biome: u8) -> (Vec<Slab>, Tops) {
        let (tx, ty) = (tile as i32 % f.w, tile as i32 / f.w);
        if (0..N * N).all(|i| self.at((tx * N + i % N, ty * N + i / N)).is_none()) { return (vec![], [None; (N * N) as usize]); }
        let mut about = About::of(self, f, (tx, ty));
        // Cells side by side share their corners: how far one is moved at a height is asked once.
        let mut moved = [(f32::NAN, [0i8; 2]); ((N + 1) * (N + 1)) as usize];
        let mut all: [Option<Piece>; (N * N) as usize] = std::array::from_fn(|i| {
            let (x, y) = (tx * N + i as i32 % N, ty * N + i as i32 / N);
            let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            let Lies::Heap(_, g) = about.cells[about.i((x, y))] else { return None };
            let own = at.map(|c| about.corner(c, g));
            // On a slope each corner has its own ground.
            let foot = |k: usize| { let inside = |c: i32, own: i32| (c as f32 + if c == own { 0.02 } else { -0.02 }) / N as f32; f.bare_at(inside(at[k].0, x), inside(at[k].1, y)) };
            let stands: [f32; 4] = std::array::from_fn(|k| foot(k) + own[k]);
            // It reaches the wall where the wall is at that height.
            let nudge = form.map_or([[0; 2]; 4], |form| std::array::from_fn(|k| {
                let was = &mut moved[((at[k].1 - ty * N) * (N + 1) + at[k].0 - tx * N) as usize];
                if was.0 == stands[k] { return was.1; }
                let (u, v) = ((at[k].0 - tx * N) as f32 / N as f32, (at[k].1 - ty * N) as f32 / N as f32);
                let o = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| form.offset(tx + a, ty + b, stands[k]));
                *was = (stands[k], [0, 1].map(|j| between(o.map(|o| o[j] as f32), u, v).round() as i8));
                was.1
            }));
            let mut near = |c: (i32, i32), k: usize| if about.rock(c) { own[k] } else { about.corner(c, g).max(0.) };
            let mut falls = |dx: i32, dy: i32| std::array::from_fn(|k| (near((at[k].0 - dx, at[k].1 - dy), k) - near((at[k].0 + dx, at[k].1 + dy), k)) * N as f32 / 2.);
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
            laid.push(piece(f, at, size, f.bare_at(at[0] + size[0] / 2., at[1] + size[1] / 2.), p.stands, p.falls, p.nudge, biome));
        } } }
        (laid, tops)
    }
    /// A stone of its own that sticks out of a cell: a level top, and its sides down into the heap, always the same one in the same place.
    fn lump(&self, f: &Floor, (x, y): (i32, i32), biome: u8) -> Vec<Slab> {
        let r = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
        let r = (r ^ r >> 15).wrapping_mul(0x2c1b_3c6d);
        let r = r ^ r >> 13;
        let part = |from: u32, of: u32| (r >> from) % of;
        let g = ground(f, (x, y));
        if part(0, 10) >= LUMPS || [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(a, b)| self.corner(f, (x + a, y + b), g) < BEARS) { return vec![]; }
        // Two or three grains from its middle to its rim, and one and a half to three high over the heap.
        let (wide, high) = ((2 + part(8, 2)) as f32 * GRAIN, (1.5 + part(12, 4) as f32 * 0.5) * GRAIN);
        let mid = [(x as f32 + 0.3 + part(16, 5) as f32 * 0.1) / N as f32, (y as f32 + 0.3 + part(20, 5) as f32 * 0.1) / N as f32];
        let lies = |x: f32, y: f32| f.bare_at(x, y) + self.over(x, y);
        let top = lies(mid[0], mid[1]) + high;
        // Its shoulders stand nearly as high as its top, so that it is a stone and not a spike, and its rim is under what lies there.
        let stands = |i: i32, j: i32| {
            let (px, py) = (mid[0] + i as f32 * wide / 2., mid[1] + j as f32 * wide / 2.);
            match i.abs().max(j.abs()) { 0 => top, 1 => top - (i.abs() + j.abs()) as f32 * 0.4 * GRAIN, _ => lies(px, py).min(top) - GRAIN }
        };
        let at: [[f32; 5]; 5] = std::array::from_fn(|i| std::array::from_fn(|j| stands(i as i32 - 2, j as i32 - 2)));
        (0..16).map(|k| {
            let (i, j) = (k / 4, k % 4);
            let tops = [at[i][j], at[i + 1][j], at[i][j + 1], at[i + 1][j + 1]];
            let (east, south) = ((tops[0] + tops[2] - tops[1] - tops[3]) / wide, (tops[0] + tops[1] - tops[2] - tops[3]) / wide);
            piece(f, [mid[0] + (i as f32 - 2.) * wide / 2., mid[1] + (j as f32 - 2.) * wide / 2.], [wide / 2.; 2], g, tops, [[east; 4], [south; 4]], [[0; 2]; 4], biome)
        }).collect()
    }
    fn at(&self, (x, y): (i32, i32)) -> Option<f32> { if x < 0 || y < 0 || x >= self.wide || y >= self.high { return None; } self.cells.get((y * self.wide + x) as usize).copied().filter(|h| *h > 0.) }
    /// How high it stands at a corner over ground that is so high, and the rim where it ends.
    fn corner(&self, f: &Floor, (x, y): (i32, i32), g: f32) -> f32 {
        corner([(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].map(|c| {
            if solid(f, c.0.div_euclid(N), c.1.div_euclid(N)) { return About::Shut; }
            self.at(c).map_or_else(|| About::Bare(ground(f, c)), |h| About::Heaped(h, ground(f, c)))
        }), g).unwrap_or(RIM)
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
/// A piece of what is heaped: from where, how large, over which ground, how high its corners stand and how steeply it falls there.
#[allow(clippy::too_many_arguments)]
fn piece(f: &Floor, at: [f32; 2], size: [f32; 2], g: f32, stands: [f32; 4], falls: [[f32; 4]; 2], nudge: [[i8; 2]; 4], biome: u8) -> Slab {
    let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
    // Where it is too thin to hide what it lies on there is a floor under it, and out of doors that is earth.
    Slab { pos: [at[0], at[1], g, g], size, meta: [FLOOR, biome | biome << 4, 0, if f.is_land() { EARTH } else { 0 }],
        // Never all level, or it would not be drawn from underneath.
        lift: lifts(g, stands).map(|l| l * 2 + if l == 0 { 2 } else { 0 }), lean: falls.map(|f| f.map(byte)), nudge, ..Default::default() }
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

    /// Where a large piece meets small ones its edge goes through their corners, or one looks through the heap there.
    #[test]
    fn a_heap_has_no_slits_in_it() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_pit(7, 4, 5, 5, 2.);
        for _ in 0..7 { for k in 0..25 { w.lab_pour(Stuff::Sand, 7.5 + (k % 5) as f32, 4.5 + (k / 5) as f32); } for _ in 0..30 { w.step(&Default::default()); } }
        let mut h = Heaps::default();
        h.follow(&w.floor, Some(&w), None, &[], 1.);
        let at = |s: &Slab, k: usize| ([s.pos[0] + (k % 2) as f32 * s.size[0], s.pos[1] + (k / 2) as f32 * s.size[1]], s.pos[2] + (s.lift[k] >> 1) as f32 / 256.);
        let (mut most, mut met) = (0f32, 0);
        // Inside the pit, where all of it is on one ground.
        let all: Vec<_> = h.slabs.iter().filter(|s| s.pos[0] >= 7. && s.pos[1] >= 4. && s.pos[0] < 12. && s.pos[1] < 9.).collect();
        for s in &all { for o in &all { for k in 0..4 {
            let (p, high) = at(o, k);
            let (u, v) = ((p[0] - s.pos[0]) / s.size[0], (p[1] - s.pos[1]) / s.size[1]);
            if !(0. ..=1.).contains(&u) || !(0. ..=1.).contains(&v) || u % 1. != 0. && v % 1. != 0. { continue; }
            met += 1;
            most = most.max((between(std::array::from_fn(|k| at(s, k).1), u, v) - high).abs());
        } } }
        println!("{} pieces meet at {met} corners, {most} apart at the most", all.len());
        assert!(met > 100 && most < MEETS + 2. / 256., "{most}");
    }

    #[test]
    fn stones_stand_out_of_quicklime_and_not_out_of_sand() {
        let out = |s: Stuff| {
            let mut w = World::lab(5);
            w.mobs.clear();
            for _ in 0..6 { w.lab_pour(s, 9.5, 7.); }
            for _ in 0..240 { w.step(&Default::default()); }
            let mut h = Heaps::default();
            h.follow(&w.floor, Some(&w), None, &[], 1.);
            // What a stone is of is smaller than any cell.
            h.slabs.iter().filter(|s| s.size[0] < 2. * GRAIN).count()
        };
        assert_eq!(out(Stuff::Sand), 0);
        let lime = out(Stuff::Quicklime);
        assert!(lime >= 16 * 3, "{lime}");
    }

    #[test]
    fn what_came_off_the_walls_is_laid_in_few_pieces_and_in_the_same_ones_once_it_is_real() {
        let (mut cells, mut laid, mut grains) = (0, 0, 0);
        for (seed, depth) in gem_asked::among(1..25).flat_map(|s| (1..4).map(move |d| (s, d))) {
            let mut w = World::lab_on(Floor::generate(seed, depth, Default::default()));
            w.mobs.clear();
            let (form, biomes) = (Form::of(&w.floor), vec![0; w.floor.tiles.len()]);
            let mut h = Heaps::default();
            assert!(h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.) && !h.follow(&w.floor, Some(&w), Some(&form), &biomes, 0.));
            (cells, laid) = (cells + h.cells.iter().filter(|h| **h > 0.).count(), laid + h.slabs.len());
            let (was, bits) = (h.slabs.clone(), h.bits.len());
            grains += bits;
            let at = |tile: usize| ((tile as i32 % w.floor.w) as f32 + 0.5, (tile as i32 / w.floor.w) as f32 + 0.5);
            // Beside a chain there may be only a stone or two. The first from the middle on that is a heap.
            let lie = &w.floor.crumbs.lie;
            let s = *lie[lie.len() / 2..].iter().find(|s| { let (x, y) = at(s.tile as usize); (0..16).any(|k| h.untouched(x - 0.4 + 0.25 * (k % 4) as f32, y - 0.4 + 0.25 * (k / 4) as f32)) }).expect("a heap");
            let (x, y) = at(s.tile as usize);
            w.lab_crumbs(x, y);
            h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            assert!(bytemuck::cast_slice::<_, u8>(&was) == bytemuck::cast_slice::<_, u8>(&h.slabs), "seed {seed}: it lies there as it lay");
            assert_eq!(bits - h.bits.len(), s.bits(&w.floor).len(), "seed {seed}: the grains have them now");
            assert!(!h.untouched(x, y));
            // Laid tile by tile it is as if it had been laid at once.
            w.pools.cells.iter_mut().filter(|c| stands_up(c.stuff)).for_each(|c| c.deep *= 0.5);
            h.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            let mut again = Heaps::default();
            again.follow(&w.floor, Some(&w), Some(&form), &biomes, 1.);
            assert!(bytemuck::cast_slice::<_, u8>(&again.slabs) == bytemuck::cast_slice::<_, u8>(&h.slabs), "seed {seed}");
        }
        println!("{cells} cells in {laid} pieces, {} a floor, and {} grains on them", laid / 72, grains / 72);
        assert!(laid * 2 < cells, "{laid} of {cells}");
    }
}
