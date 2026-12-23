//! How high things are: which way feet may go, and what bears a body. Everybody asks here; sight is `nav::sees`.
//!
//! `Floor.tall` is set by whoever builds a floor with edges, flights or decks. Without it a floor is only bumpy, nothing here
//! stops anybody, and every question is answered as it was before there were levels.

use crate::map::*;

/// The most feet climb from one place to the next, for everybody, and the most they go down without falling.
pub const CLIMB: f32 = 0.4;
/// From one floor of a building to the next.
pub const STOREY: f32 = 2.5;
/// How high one step of a flight is.
pub const RISER: f32 = 0.25;
/// What is kept free over a head.
const HEAD: f32 = 1.5;
/// The four neighbours, in the order everything here has them: east, west, south, north.
pub const WAYS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// No way there.
pub const NOWHERE: u32 = u32::MAX;

/// What feet can do from one place to the next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go { Walk, /// Down, so far, and not back up.
    Drop(f32), /// Up, so far: more than feet climb. Whether hands can is not said here.
    Rise(f32), /// Stone, or no room to stand.
    Shut }

/// Built steps in a tile: which of `WAYS` they go up, and how many.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steps { pub up: u8, pub n: u8 }
impl Steps {
    pub fn read(b: u8) -> Option<Steps> { (b > 0).then_some(Steps { up: b & 3, n: b >> 2 }) }
    pub fn byte(self) -> u8 { self.up | self.n << 2 }
    /// Which step a point of the tile is on, counted from the lowest. `u`, `v`: how far east and south in the tile.
    pub fn on(self, u: f32, v: f32) -> u8 { let k = match self.up { 0 => u, 1 => 1. - u, 2 => v, _ => 1. - v }; ((k * self.n as f32) as u8).min(self.n - 1) }
}

/// The ground at a point of a tile whose middle is so high, and what is built in it.
pub fn rises(middle: f32, steps: Option<Steps>, u: f32, v: f32) -> f32 { steps.map_or(middle, |s| middle + (s.on(u, v) as f32 + 1. - s.n as f32 * 0.5) * RISER) }

impl Floor {
    pub fn steps_in(&self, i: usize) -> Option<Steps> { self.treads.get(i).copied().and_then(Steps::read) }
    /// Lays a flight's steps in a tile, going up from `low`. Its `ground` is half way up it.
    pub fn lay_steps(&mut self, i: usize, s: Steps, low: f32) {
        if self.treads.is_empty() { self.treads = vec![0; self.tiles.len()]; }
        self.treads[i] = s.byte();
        self.ground[i] = low + s.n as f32 * RISER * 0.5;
        self.tall = true;
    }
    /// Whether the ground of a tile is the same all over it.
    pub(crate) fn lies_level(&self, i: usize) -> bool { self.steps_in(i).is_none() && !self.slopes(i) }
    /// The ground of a tile at a point of it: steps, a slope from corner to corner, or level.
    pub(crate) fn ground_in(&self, i: usize, u: f32, v: f32) -> f32 {
        if self.slopes(i) { return crate::land::rise(self.corners(i as i32 % self.w, i as i32 / self.w), u, v); }
        rises(self.ground[i], self.steps_in(i), u, v)
    }
    /// What bears a body whose feet are at `z`: the highest thing there that it can stand on without climbing.
    #[inline]
    pub fn bears(&self, x: f32, y: f32, _z: f32) -> f32 { self.ground_at(x, y) }
    /// What feet can do between two neighbouring tiles. Doors and furniture are not asked about.
    pub fn feet(&self, from: usize, to: usize) -> Go {
        if !self.tiles[from].open() || !self.tiles[to].open() { return Go::Shut; }
        let w = self.w;
        let Some(d) = WAYS.iter().position(|d| from as i32 + d.0 + d.1 * w == to as i32) else { return Go::Shut };
        // On both sides of the border between them, in its middle.
        let rim = |i: usize, d: usize| { let (a, b) = WAYS[d]; self.ground_in(i, 0.5 + a as f32 * 0.499, 0.5 + b as f32 * 0.499) };
        let (a, b) = (rim(from, d), rim(to, d ^ 1));
        let built = self.steps_in(from).is_some() || self.steps_in(to).is_some();
        let by = if built { b - a } else { let m = self.ground[to] - self.ground[from]; if m.abs() > (b - a).abs() { m } else { b - a } };
        if self.ceil[to] - a.max(b) < HEAD { Go::Shut } else if by > CLIMB + 1e-3 { Go::Rise(by) } else if by < -CLIMB - 1e-3 { Go::Drop(-by) } else { Go::Walk }
    }
    /// Whether a body with its feet at `z` is kept out of a point by how high or how low it is there.
    #[inline]
    pub(crate) fn walls_off(&self, x: f32, y: f32, z: f32) -> bool { self.bears(x, y, z) > z + CLIMB + 1e-3 || self.ceil_at(x, y) < z + HEAD }
}

/// Where each way out of each tile leads for whoever walks, there and back. Only a tall floor has one.
#[derive(Default, Debug)]
pub struct Feet(pub Vec<[u32; 4]>);
impl Feet {
    /// Whether one can walk from a tile to one of the eight round it: past a corner only if both ways round it lead there.
    pub fn leads(&self, i: i32, dx: i32, dy: i32) -> bool {
        let go = |i: u32, d: usize| if i == NOWHERE { NOWHERE } else { self.0[i as usize][d] };
        let (h, v) = ((dx < 0) as usize, 2 + (dy < 0) as usize);
        let i = i as u32;
        match (dx, dy) { (0, 0) => true, (_, 0) => go(i, h) != NOWHERE, (0, _) => go(i, v) != NOWHERE, _ => { let to = go(go(i, h), v); to != NOWHERE && to == go(go(i, v), h) } }
    }
    pub fn of(f: &Floor) -> Option<std::sync::Arc<Feet>> {
        f.tall.then(|| std::sync::Arc::new(Feet((0..f.tiles.len()).map(|i| WAYS.map(|(a, b)| {
            let (x, y) = (i as i32 % f.w + a, i as i32 / f.w + b);
            if x < 0 || y < 0 || x >= f.w || y >= f.h { return NOWHERE; }
            let j = (y * f.w + x) as usize;
            // A door that is stone or shut now may open: the walls are for `blocked` to say.
            if !f.tiles[i].open() || !f.tiles[j].open() || f.feet(i, j) == Go::Walk { j as u32 } else { NOWHERE }
        })).collect())))
    }
}
