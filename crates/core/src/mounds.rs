//! How high what is heaped (`heaps.rs`) lies over the ground, for feet, sight and shots. The cells hold how much there is; this is
//! the shape they make together, from corner to corner, as `render/heaps.rs` draws it. It is worked out anew a few times a second
//! while something slides, and lies with the floor in between: `Floor::ground_at` has it in it, and `bare_at` has not.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use std::cell::Cell;
use crate::heights::HEAD;
use crate::map::Floor;
use crate::state::*;
use crate::tuning::heaps::{HIGH, TALL};
use crate::tuning::wet::CELLS;
use crate::piles::high;
use gem_matter::bank::stands_up;

/// Corners of cells in a tile, each way.
const SIDE: i32 = CELLS + 1;
/// Two cells whose ground differs by more than this have a ledge between them, and each heap ends at it.
const LEDGE: f32 = 0.2;
/// A line is looked at so often on its way, in tiles; and what lies no higher than that stops nothing.
const STEP: f32 = 0.1;
/// So many cells the widest body reaches from its middle.
const WIDE: i32 = 2;
/// So many beats go by between two looks.
const LOOKS: u32 = 5;

/// The tiles something is heaped on, in order, and how high it is at each corner of their cells; and what that was made of.
#[derive(Clone, Default, Debug)]
pub struct Mounds { lie: Vec<(u32, [f32; (SIDE * SIDE) as usize])>, sum: u32 }
crate::pack::pack!(Mounds { lie, sum });
/// What one of the four cells about a corner is: rock, bare ground, or ground with so much heaped on it.
#[derive(Clone, Copy)]
pub enum About { Shut, Bare(f32), Heaped(f32, f32) }
/// How high a heap stands at a corner, over ground that is so high: in the middle of what the cells about it are. None where it
/// ends. In a pit it leans on the side of it, and where it is higher than the sill it comes down to that and runs out over it.
pub fn corner(about: [About; 4], g: f32) -> Option<f32> {
    let (mut sum, mut n, mut most) = (0., 0., f32::MAX);
    for c in about {
        let (h, on) = match c { About::Shut => continue, About::Bare(on) => (0., on), About::Heaped(h, on) => (h, on) };
        if on - g >= LEDGE { most = most.smaller(on - g + h); }
        else if !matches!(c, About::Heaped(..)) { return None; }
        else if g - on < LEDGE { sum += h; n += 1.; }
        else if on + h >= g { sum += on + h - g; n += 1.; }
        else { return None; }
    }
    (n > 0.).then(|| (sum / n).smaller(most))
}

impl Mounds {
    pub(crate) fn none(&self) -> bool { self.lie.is_empty() }
    pub(crate) fn tile(&self, i: usize) -> Option<&[f32; (SIDE * SIDE) as usize]> { self.lie.binary_search_by_key(&(i as u32), |l| l.0).ok().map(|k| &self.lie[k].1) }
    pub(crate) fn on(&self, i: usize) -> bool { self.tile(i).is_some() }
    /// How high at its highest: between two places it is never higher than both.
    pub(crate) fn top(&self, i: usize) -> f32 { self.tile(i).map_or(0., |h| h.iter().copied().fold(0., Alike::larger)) }
    /// How high at a point of a tile.
    pub(crate) fn over(&self, i: usize, u: f32, v: f32) -> f32 {
        let Some(h) = self.tile(i) else { return 0. };
        let (u, v) = ((u * CELLS as f32).larger(0.), (v * CELLS as f32).larger(0.));
        let (a, b) = ((u as i32).smaller(CELLS - 1), (v as i32).smaller(CELLS - 1));
        let (u, v) = (u - a as f32, v - b as f32);
        let h = |x: i32, y: i32| h[((b + y) * SIDE + a + x) as usize];
        (h(0, 0) * (1. - u) + h(1, 0) * u) * (1. - v) + (h(0, 1) * (1. - u) + h(1, 1) * u) * v
    }
    pub(crate) fn sane(&self, n: usize) -> bool { self.lie.iter().all(|l| (l.0 as usize) < n && l.1.iter().all(|h| (0. ..=TALL * HIGH).contains(h))) && self.lie.windows(2).all(|l| l[0].0 < l[1].0) }
}

impl Floor {
    /// Where a line from a point in space, climbing `tilt` for each tile, goes into what is heaped, if it does before `reach`.
    pub fn mound_ahead(&self, (x, y, z): crate::nav::Point, angle: f32, tilt: f32, reach: f32) -> Option<f32> {
        if self.heaps.none() { return None; }
        let (dx, dy) = (angle.cosine(), angle.sine());
        (1..(reach / STEP) as i32).map(|k| k as f32 * STEP).find(|d| { let (px, py) = (x + dx * d, y + dy * d); self.heaps.on(self.idx(px, py)) && z + tilt * d < self.ground_at(px, py) && self.ground_at(px, py) > self.bare_at(px, py) + STEP })
    }
}

/// The bare ground of a floor while nothing changes it. Each heaped cell asks for that of all round it, and a blast has the heaps laid
/// anew for every tile it bites: so what holds for a whole tile is looked up once, and so is the middle of each cell.
struct Under<'a> { f: &'a Floor, tiles: Vec<Cell<Option<Plot<'a>>>>, cells: Vec<Cell<Option<f32>>> }
/// How high a tile is, where that is the same all over it, and what was cut out of its flags; `cuts` is None where a shaft or a bore goes down.
#[derive(Clone, Copy)]
struct Plot<'a> { even: Option<f32>, cuts: Option<&'a [[i32; 3]]> }

impl<'a> Under<'a> {
    fn new(f: &'a Floor, cells: usize) -> Self { Under { f, tiles: vec![Cell::new(None); f.tiles.len()], cells: vec![Cell::new(None); cells] } }
    fn plot(&self, i: usize) -> Plot<'a> {
        if let Some(p) = self.tiles[i].get() { return p; }
        let f = self.f;
        let whole = f.shaft_port(i, false).is_none() && f.walls.bore_pockets(i).is_empty();
        let p = Plot { even: (f.steps_in(i).is_none() && !f.slopes(i)).then(|| f.ground[i]), cuts: whole.then(|| f.walls.paving_cut(i, false)) };
        self.tiles[i].set(Some(p));
        p
    }
    /// `Floor::bare_in`.
    fn at_corner(&self, i: usize, u: f32, v: f32) -> f32 { self.plot(i).even.unwrap_or_else(|| self.f.bare_in(i, u, v)) }
    /// `Floor::bare_at` in the middle of a cell.
    fn at_cell(&self, at: usize, (x, y): (f32, f32)) -> f32 {
        if let Some(z) = self.cells[at].get() { return z; }
        let i = self.f.idx(x, y);
        let z = match self.plot(i).cuts {
            Some(cuts) => self.at_corner(i, x - x.floor(), y - y.floor()) - Floor::recess(cuts, &[], x, y),
            None => self.f.bare_at(x, y),
        };
        self.cells[at].set(Some(z));
        z
    }
}

/// How high the middle of a stone lies over a heap it has come to light on.
const BARED: f32 = 0.1;

impl World {
    /// The shape of all heaps, if any of them is another than before.
    pub(crate) fn mounds_step(&mut self) { if self.pools.run.beat.is_multiple_of(LOOKS) { self.mounds_lie(); } }
    pub(crate) fn mounds_lie(&mut self) {
        let heaped = || self.pools.cells.iter().filter(|c| stands_up(c.stuff));
        // The same whatever order they are listed in.
        let sum = heaped().fold(0u32, |s, c| s.wrapping_add((c.at + 1).wrapping_mul(0x9e37_79b1) ^ (c.on + c.deep).to_bits().wrapping_mul(0x85eb_ca6b)));
        if sum == self.floor.heaps.sum { return; }
        let (f, p, w) = (&self.floor, &self.pools, self.pools.w);
        let under = Under::new(f, (w * p.h) as usize);
        // How high each lies and over what ground, in the places they have among the pools.
        let lies: Vec<Option<(f32, f32)>> = p.cells.iter().map(|c| stands_up(c.stuff).then(|| { (high(c), under.at_cell(c.at as usize, p.spot(c.at))) })).collect();
        let shut = |(x, y): (i32, i32)| { let (x, y) = (x.div_euclid(CELLS), y.div_euclid(CELLS)); x < 0 || y < 0 || x >= f.w || y >= f.h || !f.tiles[(y * f.w + x) as usize].open() };
        let about = |c: (i32, i32)| {
            if shut(c) { return About::Shut; }
            let at = (c.1 * w + c.0) as u32;
            let lies = p.place(at).and_then(|i| lies[i]);
            lies.map_or_else(|| About::Bare(under.at_cell(at as usize, p.spot(at))), |(h, on)| About::Heaped(h, on))
        };
        // From west to east, whatever order they are listed in.
        let mut order: Vec<(i32, i32)> = p.cells.iter().zip(&lies).filter_map(|(c, l)| l.map(|_| (c.at as i32 % w, c.at as i32 / w))).collect();
        order.sort_unstable();
        let (mut lie, mut place): (Vec<(u32, [f32; (SIDE * SIDE) as usize])>, _) = (vec![], vec![0usize; f.tiles.len()]);
        for (x, y) in order {
            let i = (y / CELLS * f.w + x / CELLS) as usize;
            // In an intact passage the heap leaves room for feet under the lower roof. A cave-in can fill that space.
            let roof = |p: i32, q: i32| { let (p, q) = (i as i32 % f.w + p, i as i32 / f.w + q); if p < 0 || q < 0 || p >= f.w || q >= f.h { return f32::MAX; } let j = (q * f.w + p) as usize; if f.tiles[j].open() { f.ceil[j] } else { f32::MAX } };
            let head = if f.collapse_reaches(i) { 0. } else { HEAD };
            let roofs: [f32; 9] = std::array::from_fn(|k| roof(k as i32 % 3 - 1, k as i32 / 3 - 1));
            if place[i] == 0 { lie.push((i as u32, [0.; (SIDE * SIDE) as usize])); place[i] = lie.len(); }
            let to = &mut lie[place[i] - 1].1;
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let near = |k: i32, d: i32| match d { -1 => k <= WIDE, 1 => k >= CELLS - WIDE, _ => true };
                let low = (0..9).filter(|k| near(x % CELLS + a, k % 3 - 1) && near(y % CELLS + b, k / 3 - 1)).fold(f32::MAX, |r, k| r.smaller(roofs[k as usize]));
                // Render and passage both add this height to the ground at the corner.
                // A slope's cell centre can be lower and leave too little headroom at the edge.
                let (u, v) = ((x % CELLS + a) as f32 / CELLS as f32, (y % CELLS + b) as f32 / CELLS as f32);
                let g = under.at_corner(i, u, v);
                let most = (low - g - head - 0.001).clamp(0., TALL * HIGH);
                to[((y % CELLS + b) * SIDE + x % CELLS + a) as usize] = corner([(-1, -1), (0, -1), (-1, 0), (0, 0)].map(|d| about((x + a + d.0, y + b + d.1))), g).unwrap_or(0.).clamp(0., most);
            }
        }
        lie.sort_by_key(|l| l.0);
        let was: Vec<f32> = self.lost.iter().map(|l| self.floor.ground_at(l.at.0, l.at.1)).collect();
        let old = std::mem::replace(&mut self.floor.heaps, Mounds { lie, sum });
        if !self.sim.dirty && self.floor.tall {
            let heaps = &self.floor.heaps;
            let touched = old.lie.iter().map(|(i, _)| *i as usize).chain(heaps.lie.iter().map(|(i, _)| *i as usize).filter(|&i| !old.on(i)));
            self.sim.dirty = touched.filter(|&i| old.tile(i) != heaps.tile(i)).any(|i| self.walk_changed_at(i));
        }
        // What comes down over broken stone buries it, and does not lift it: once that is down it is held as it lies.
        for (l, was) in self.lost.iter_mut().zip(was) {
            let more = self.floor.ground_at(l.at.0, l.at.1) - was;
            let Some(reach) = l.shard.as_ref().map(|s| s.reach) else { continue };
            // Where that goes away again it comes to light, and then lies on it.
            let to = if more > 0. { l.at.2 - more } else if l.at.2 < BARED { (l.at.2 - more).smaller(BARED) } else { continue };
            if more > 0. && l.at.2 < reach * 0.7 { l.lies(); }
            // It is drawn by its parts.
            for p in &mut l.parts { p.at.2 += to - l.at.2; }
            l.at.2 = to;
        }
    }
}

#[test]
fn a_low_heap_leaves_the_walking_graph_cached() {
    let mut w = World::lab(7);
    w.floor.tall = true;
    w.rebuild();
    let (x, y) = (w.player.x, w.player.y);
    let cell = w.pools.cell(x, y);
    assert!(w.heap_comes(cell, gem_matter::Stuff::Earth, 0.0625, 0.) > 0.);
    w.mounds_lie();
    assert!(w.floor.heaps.on(w.floor.idx(x, y)));
    assert!(!w.sim.dirty, "the heap leaves enough headroom to keep every route");
}
