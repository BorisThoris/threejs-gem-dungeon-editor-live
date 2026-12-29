//! How high things are: which way feet may go, and what bears a body. Everybody asks here; sight is `nav::sees`.
//!
//! `Floor.tall` is set by whoever builds a floor with edges, flights or decks. Without it a floor is only bumpy, nothing here
//! stops anybody, and every question is answered as it was before there were levels.

use gem_matter::same::Alike;
use crate::map::*;

/// The most feet climb from one place to the next, for everybody, and the most they go down without falling.
pub const CLIMB: f32 = 0.4;
/// From one floor of a building to the next.
pub const STOREY: f32 = 2.5;
/// How high one step of a flight is.
pub const RISER: f32 = 0.25;
/// What has to be free over the feet of whoever stands upright.
pub const HEAD: f32 = 1.5;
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
    pub fn on(self, u: f32, v: f32) -> u8 { let k = match self.up { 0 => u, 1 => 1. - u, 2 => v, _ => 1. - v }; ((k * self.n as f32) as u8).smaller(self.n - 1) }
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
    pub(crate) fn lies_level(&self, i: usize) -> bool { self.steps_in(i).is_none() && !self.slopes(i) && !self.heaps.on(i) }
    /// The ground of a tile at a point of it, with what is heaped there.
    pub(crate) fn ground_in(&self, i: usize, u: f32, v: f32) -> f32 { self.bare_in(i, u, v) + self.heaps.over(i, u, v) }
    /// The ground alone: steps, a slope from corner to corner, or level.
    pub(crate) fn bare_in(&self, i: usize, u: f32, v: f32) -> f32 {
        if self.slopes(i) { return crate::land::rise(self.corners(i as i32 % self.w, i as i32 / self.w), u, v); }
        rises(self.ground[i], self.steps_in(i), u, v)
    }
    /// The same in the middle of each of the four sides of a tile, just within it.
    fn rims(&self, i: usize) -> [f32; 4] {
        let slope = self.slopes(i).then(|| self.corners(i as i32 % self.w, i as i32 / self.w));
        WAYS.map(|(a, b)| {
            let (u, v) = (0.5 + a as f32 * 0.499, 0.5 + b as f32 * 0.499);
            slope.map_or_else(|| rises(self.ground[i], self.steps_in(i), u, v), |c| crate::land::rise(c, u, v))
        })
    }
    /// What bears a body whose feet are at `z`: the highest thing there that it can stand on without climbing.
    #[inline]
    pub fn bears(&self, x: f32, y: f32, z: f32) -> f32 {
        self.bears_with(x, y, z, crate::tuning::PLAYER_R)
    }
    pub(crate) fn bears_with(&self, x: f32, y: f32, z: f32, radius: f32) -> f32 {
        let i = self.idx(x, y);
        let mut ground = self.ground_at(x, y);
        if let Some(port) = self.shaft_port(i, false).filter(|p| p.contains(x, y) && !p.fits_body(x, y, radius)) {
            let [u, v, a, b] = port.bounds;
            for (p, q) in [(u - 0.001, y), (a, y), (x, v - 0.001), (x, b)] {
                if (p - x).abs() + (q - y).abs() <= radius { ground = ground.larger(self.ground_at(p, q)); }
            }
        }
        match self.deck_over(i) { Some(k) => { let top = self.deck_faces(k).1; if top <= z + CLIMB + 1e-3 { top.larger(ground) } else { ground } } None => ground }
    }
    /// What is over the head of a body whose feet are at `z`: the roof, or the deck it is under.
    pub fn roof_over(&self, x: f32, y: f32, z: f32) -> f32 {
        let i = self.idx(x, y);
        let roof = if self.shaft_port(i, true).is_some_and(|p| p.contains(x, y) && !p.fits_body(x, y, crate::tuning::PLAYER_R)) {
            self.ceil[i]
        } else { self.ceil_at(x, y) };
        match self.deck_over(i) { Some(k) => { let (under, top) = self.deck_faces(k); if top <= z + CLIMB + 1e-3 { roof } else { under.smaller(roof) } } None => roof }
    }
    /// What feet can do between two neighbouring places: tiles, or the decks over them (see `decks`). Doors and furniture are not
    /// asked about, and `HEAD` has to be free.
    pub fn feet(&self, from: usize, to: usize) -> Go { self.feet_over(from, to, |i, d| self.rims(i)[d]) }
    /// The same for somebody who has the `rims` of the tiles.
    fn feet_over(&self, from: usize, to: usize, bare: impl Fn(usize, usize) -> f32) -> Go {
        let (i, j) = (self.tile_of(from), self.tile_of(to));
        if !self.tiles[i].open() || !self.tiles[j].open() { return Go::Shut; }
        let w = self.w;
        let Some(d) = WAYS.iter().position(|d| i as i32 + d.0 + d.1 * w == j as i32) else { return Go::Shut };
        let decked = |p: usize| p.checked_sub(self.tiles.len());
        // On both sides of the border between them, in its middle.
        let rim = |p: usize, d: usize| match decked(p) { Some(k) => self.deck_faces(k).1, None => bare(p, d) };
        // What is heaped there gives way to feet, and is in the way of heads: see `walls_off`.
        let heap = |p: usize, d: usize| if decked(p).is_some() { 0. } else { let (a, b) = WAYS[d]; self.heaps.over(p, 0.5 + a as f32 * 0.499, 0.5 + b as f32 * 0.499) };
        let mid = |p: usize| decked(p).map_or_else(|| self.ground[p], |k| self.deck_faces(k).1);
        let roof = |p: usize| match self.deck_over(self.tile_of(p)) { Some(k) if p < self.tiles.len() => self.deck_faces(k).0.smaller(self.ceil[p]), _ => self.ceil[self.tile_of(p)] };
        let (a, b) = (rim(from, d), rim(to, d ^ 1));
        let built = from < self.tiles.len() && self.steps_in(from).is_some() || to < self.tiles.len() && self.steps_in(to).is_some();
        let by = if built { b - a } else { let m = mid(to) - mid(from); if m.abs() > (b - a).abs() { m } else { b - a } };
        if roof(to).smaller(roof(from)) - (a + heap(from, d)).larger(b + heap(to, d ^ 1)) < HEAD { Go::Shut } else if by > CLIMB + 1e-3 { Go::Rise(by) } else if by < -CLIMB - 1e-3 { Go::Drop(-by) } else { Go::Walk }
    }
    /// Whether a body with its feet at `z`, that needs `head` over them, is kept out of a point by how high or how low it is there.
    /// What is heaped gives way to feet, however steep its side is: only the ground under it can be too high.
    #[inline]
    pub(crate) fn walls_off(&self, x: f32, y: f32, z: f32, head: f32) -> bool {
        let most = z + CLIMB + 1e-3;
        self.bears(x, y, z) > most && (!self.heaps.on(self.idx(x, y)) || self.bare_at(x, y) > most) || self.roof_over(x, y, z) < z + head
    }
}

/// Where each way out of each place leads for whoever walks, there and back, and which tile each deck is over. Only a tall floor
/// has one.
#[derive(Default, Debug)]
pub struct Feet { pub ways: Vec<[u32; 4]>, pub decks: Vec<u32> }
impl Feet {
    fn go(&self, i: u32, d: usize) -> u32 { if i == NOWHERE { NOWHERE } else { self.ways[i as usize][d] } }
    /// Where one comes to that walks from a place to one of the eight round it, if one can: past a corner only if both ways
    /// round it lead to the same.
    pub fn leads(&self, i: usize, dx: i32, dy: i32) -> Option<usize> {
        let (h, v) = ((dx < 0) as usize, 2 + (dy < 0) as usize);
        let i = i as u32;
        let to = match (dx, dy) { (0, 0) => i, (_, 0) => self.go(i, h), (0, _) => self.go(i, v), _ => { let to = self.go(self.go(i, h), v); if to == self.go(self.go(i, v), h) { to } else { NOWHERE } } };
        (to != NOWHERE).then_some(to as usize)
    }
    pub fn tile_of(&self, place: usize) -> usize { let n = self.ways.len() - self.decks.len(); if place < n { place } else { self.decks[place - n] as usize } }
    fn across(f: &Floor, p: usize, (a, b): (i32, i32), bare: impl Fn(usize, usize) -> f32) -> u32 {
        let n = f.tiles.len();
        let i = f.tile_of(p);
        let (x, y) = (i as i32 % f.w + a, i as i32 / f.w + b);
        if !f.inside(x, y) { return NOWHERE; }
        let j = (y * f.w + x) as usize;
        // A door that is stone or shut now may open: the walls are for `blocked` to say.
        if p < n && (!f.tiles[i].open() || !f.tiles[j].open()) { return j as u32; }
        // Over there one may stand on the ground or on a deck, never both by the same step.
        [Some(j), f.deck_over(j).map(|k| n + k)].into_iter().flatten().find(|&q| f.feet_over(p, q, &bare) == Go::Walk).map_or(NOWHERE, |q| q as u32)
    }
    /// Any step into or out of this tile changed, including a step between ground and a deck.
    pub(crate) fn changed_at(&self, f: &Floor, tile: usize) -> bool {
        let n = f.tiles.len();
        if self.ways.len() != n + f.decks.len() { return true; }
        let changed = |i, d: usize| {
            [Some(i), f.deck_over(i).map(|k| n + k)].into_iter().flatten()
                .any(|p| self.ways[p][d] != Self::across(f, p, WAYS[d], |i, d| f.rims(i)[d]))
        };
        WAYS.iter().enumerate().any(|(d, &(dx, dy))| {
            let (x, y) = (tile as i32 % f.w + dx, tile as i32 / f.w + dy);
            f.inside(x, y) && (changed(tile, d) || changed((y * f.w + x) as usize, d ^ 1))
        })
    }
    pub fn of(f: &Floor) -> Option<std::sync::Arc<Feet>> {
        if !f.tall { return None; }
        let n = f.tiles.len();
        // Eight questions are about the rims of the same tile, and a slope has to look round each of its corners for them.
        let rims = vec![std::cell::OnceCell::new(); n];
        let bare = |i: usize, d: usize| rims[i].get_or_init(|| f.rims(i))[d];
        let ways = (0..n + f.decks.len()).map(|p| WAYS.map(|d| Self::across(f, p, d, bare))).collect();
        Some(std::sync::Arc::new(Feet { ways, decks: f.decks.iter().map(|d| d.tile).collect() }))
    }
}
