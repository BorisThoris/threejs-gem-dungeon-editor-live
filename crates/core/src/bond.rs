//! How a wall is laid. Stones of unlike length and height in level courses, two deep, never joint over joint, long and short by
//! turns at the corners, with one long one over a door: worked out from what was built there and the number of the floor, a tile
//! at a time, and the same whoever asks and from whichever end. All in whole grains, and nothing of it is kept.
//!
//! Every tile's height is brought level, and split into courses alike all over the floor for each way of building. What is
//! settled first are the ends of a wall, its corners, lintels and the stones two courses high. The lowest course of a tile's
//! height is laid blind, each other keeps off the joints below it, and the last off those above it too: so nobody has to know
//! more of a wall than a few tiles to each side.

use gem_matter::same::Alike;
use crate::building::SIDES;
use crate::map::{Biome, Floor, Tile};
use crate::tuning::bond::*;
use gem_matter::Stuff;
use gem_matter::slow::{self, breath};
use std::cell::{Ref, RefCell};
use gem_matter::same::Found;

/// Grains in a tile, and in what is one stone deep.
pub const TILE: i32 = 24;
pub const DEEP: i32 = 12;
/// The lowest tile's height there may be wall in, and the first one above all walls.
const LIFTS: (i32, i32) = (-1, 7);
const LAND_LIFTS: (i32, i32) = (-2, 24);
/// How far past what somebody asks about a course is laid out, that under it, and what is settled before either: enough that
/// nobody is told of another joint for having asked elsewhere.
const PAST: i32 = 72;
const NEAR: i32 = 100;
const FAR: i32 = 130;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Is { /// Rock that nobody sees.
    #[default] Rock, Room, Wall, /// A way through with wall over it, from `lo` on.
    Under }
/// What was built in a tile, as whoever built the floor left it: nothing that happens there later changes how a wall was laid.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Plot { pub is: Is, pub way: u8, pub lo: i16, pub hi: i16 }
crate::pack::pack_enum!(Is { Rock, Room, Wall, Under });
crate::pack::pack!(Plot { is, way, lo, hi });

impl Plot {
    /// The low half of `way` is the bond. The high half names the roomward face of a bank, if there is one.
    pub(crate) fn style(self) -> u8 { self.way & 15 }
    pub(crate) fn backing(self) -> Option<usize> { ((self.way >> 4) as usize).checked_sub(1) }
    pub(crate) fn backs(&mut self, side: usize) { self.way = self.style() | ((side as u8 + 1) << 4); }
    pub(crate) fn sane(self) -> bool {
        (self.style() as usize) < WAYS.len() && self.backing().is_none_or(|d| d < SIDES.len() && self.is == Is::Wall)
    }

    pub(crate) fn land_wall(ground: f32, top: f32, material: Biome) -> Self {
        let grains = |h: f32| (h * TILE as f32).round() as i16;
        Self { is: Is::Wall, way: way(crate::tread::faced(material), false, material), lo: grains(ground), hi: grains(top) }
    }

    /// The material implied by the bond of a constructed wall above ground.
    pub(crate) fn land_biome(&self) -> Option<Biome> {
        matches!(self.is, Is::Wall | Is::Under).then_some(match self.way {
            4 => Biome::Timber,
            3 => Biome::Cistern,
            _ => Biome::Stone,
        })
    }
}

/// One stone: whose tile its middle is in, its number there, and where it lies in the world, in grains.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stone { pub x: i32, pub y: i32, pub key: u16, pub from: [i32; 3], pub to: [i32; 3], /// A number of its own for whatever is its own.
    pub own: u32 }
impl Stone {
    pub fn volume(&self) -> i32 { (0..3).map(|k| self.to[k] - self.from[k]).product() }
    /// Every tile it reaches into.
    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (a, b) = (self.from.map(|v| v.div_euclid(TILE)), self.to.map(|v| (v - 1).div_euclid(TILE)));
        (a[1]..=b[1]).flat_map(move |y| (a[0]..=b[0]).map(move |x| (x, y)))
    }
}
/// The lower of the two that lie one on the other is the lower number.
pub fn course(key: u16) -> u16 { key >> 9 }

pub(crate) fn hash(a: i32, b: i32, c: i32, salt: u32) -> u32 {
    let mut x = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77).rotate_left(9) ^ (c as u32).wrapping_mul(0xc2b2_ae3d).rotate_left(17) ^ salt.wrapping_mul(0x27d4_eb2f);
    x = (x ^ x >> 15).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ x >> 12).wrapping_mul(0x297a_2d39);
    x ^ x >> 15
}
pub(crate) fn within(k: u32, n: i32) -> i32 { (((k >> 8) as u64 * n.max(0) as u64) >> 24) as i32 }
/// A number for something of a stone's own, from 0 to under `n`.
pub fn dice(own: u32, what: i32, n: i32) -> i32 { within(hash(own as i32, what, 0, 77), n) }
/// How far a side of it stands out, in quarters of a grain, or sits back.
pub fn stands_out(way: &Way, own: u32, side: usize) -> i32 {
    let r = dice(own, side as i32 * 4, 1000) as u32;
    let k = way.out.iter().position(|o| r < o.0).unwrap_or(0);
    let low = if k == 0 { 0 } else { way.out[k - 1].1 + 1 };
    let v = low + dice(own, side as i32 * 4 + 1, way.out[k].1 - low + 1);
    if dice(own, side as i32 * 4 + 2, 2) == 0 { v } else { -v.smaller(BACK) }
}

/// The first of the two ways in which rock lies that was dug into.
pub const ROCK: u8 = 5;
fn way(of: Stuff, bare: bool, biome: Biome) -> u8 {
    match biome {
        _ if of == Stuff::Wood => 4,
        _ if bare => 2,
        _ if of == Stuff::Brick => 3,
        Biome::Moss | Biome::Bone => 2,
        _ => 1,
    }
}

/// What stands in every tile, for `Walls` to keep from the day the floor is made.
pub fn plots(f: &Floor) -> Vec<Plot> {
    let grains = |h: f32| (h * TILE as f32).round() as i32;
    let near = |i: usize, all: bool| (-1..=1).flat_map(move |b| (-1..=1).map(move |a| (a, b))).filter(move |d| (d.0 != 0 || d.1 != 0) && (all || d.0 == 0 || d.1 == 0))
        .map(move |d| (i as i32 % f.w + d.0, i as i32 / f.w + d.1)).filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < f.w && p.1 < f.h).map(|p| (p.1 * f.w + p.0) as usize);
    let mut all: Vec<Plot> = (0..f.tiles.len()).map(|i| {
        if f.tiles[i].open() { return Plot { is: Is::Room, ..Plot::default() }; }
        if f.tiles[i] != Tile::Wall { return Plot::default(); }
        if f.is_land() {
            if f.soil.get(i) != Some(&crate::land::Soil::Built) { return Plot::default(); }
            let mut plot = Plot::land_wall(f.ground[i], f.ceil[i], f.near_at(i));
            if f.walls.plots.get(i).is_some_and(|p| p.way == MEGALITHIC)
                || f.walls.plots.is_empty() && crate::earth::yard_masonry(f, i)
            { plot.way = MEGALITHIC; }
            return plot;
        }
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for j in near(i, true).filter(|j| f.tiles[*j].open()) { (lo, hi) = (lo.smaller(grains(f.ground[j])), hi.larger(grains(f.ceil[j]))); }
        if lo >= hi { return Plot::default(); }
        Plot { is: Is::Wall, way: way(f.faced(i), f.bare(i), f.near_at(i)), lo: lo.larger(LIFTS.0 * TILE) as i16, hi: hi.smaller(LIFTS.1 * TILE) as i16 }
    }).collect();
    // Over a door the wall goes on.
    for i in 0..all.len() { if all[i].is == Is::Room && f.door_at[i] >= 0 {
        let (lo, hi) = (grains(f.ceil[i]), near(i, false).filter(|j| f.tiles[*j].open()).map(|j| grains(f.ceil[j])).max().unwrap_or(0).smaller(LIFTS.1 * TILE));
        let Some(j) = near(i, false).find(|j| all[*j].is == Is::Wall) else { continue };
        if hi > lo + 2 { all[i] = Plot { is: Is::Under, way: all[j].way, lo: lo as i16, hi: hi as i16 }; }
    } }
    all
}

/// A course: which tile's height it is in, the how manieth there and of how many; from how high on, how high; every other is odd.
#[derive(Clone, Copy)]
struct Bed { lift: i32, nth: i32, of: i32, from: i32, tall: i32, odd: bool }
/// Whoever built one kind of wall on one floor.
struct Mason<'a> { plots: &'a [Plot], wide: i32, seed: u32, n: u8, way: &'static Way, beds: Vec<Bed>, /// `lies` of every half tile each way, if whoever asks wants most of them.
    known: Vec<Lies>, had: RefCell<Had> }
/// What has been worked out of the rows of a floor, by which way, row and course: from where to where, and what there is.
#[derive(Default)]
struct Had { /// How far each row goes that anybody will ask about: it is worked out all along at the first question.
    rows: Found<(usize, i32), (i32, i32)>, ends: Found<(usize, i32, usize), Known<(i32, i32)>>, joints: Found<(usize, i32, usize), Known<i32>> }
type Known<T> = (i32, i32, Vec<T>);

/// A single tile draws just its own joints. A whole floor keeps the row, so a course can read its share in place.
enum Joints<'a> { Own(Vec<i32>), Row(Ref<'a, [i32]>) }
impl Joints<'_> {
    fn slice(&self) -> &[i32] { match self { Self::Own(v) => v, Self::Row(r) => r } }
    // Only the list that has to be sorted together with another course needs a copy.
    fn own(self) -> Vec<i32> { match self { Self::Own(v) => v, Self::Row(r) => r.to_vec() } }
}
/// Which way courses run in a quarter of a tile.
#[derive(Clone, Copy, PartialEq)]
enum Lies { /// No wall of ours.
    Not, Along(u8), /// Round a corner, by turns.
    Turns, /// There is a way through beside it, and it goes by the height.
    Asks }
/// Stones laid one after the other: along x if `a` is 0, and how many stones' depth from the edge of the map.
#[derive(Clone, Copy)]
struct Line { a: usize, row: i32, seed: u32 }

impl Mason<'_> {
    fn of(plots: &[Plot], wide: i32, seed: u32, n: u8, lifts: (i32, i32)) -> Mason<'_> {
        let way = &WAYS[n as usize];
        let (mut beds, mut odd) = (vec![], false);
        for lift in lifts.0 - 1..=lifts.1 {
            let of = if lift == HEAD.0 { way.head } else { way.splits };
            let s = of[within(hash(lift, 0, 0, seed ^ way.seed ^ 0x51), of.len() as i32) as usize];
            let mut from = lift * TILE;
            for (nth, tall) in s.iter().enumerate() { beds.push(Bed { lift, nth: nth as i32, of: s.len() as i32, from, tall: *tall, odd }); from += tall; odd = !odd; }
        }
        Mason { plots, wide, seed: seed ^ way.seed, n, way, beds, known: vec![], had: Default::default() }
    }
    fn plot(&self, x: i32, y: i32) -> Plot { if x < 0 || y < 0 || x >= self.wide { return Plot::default(); } self.plots.get((y * self.wide + x) as usize).copied().unwrap_or_default() }
    /// What is there at the height of a course.
    fn is(&self, x: i32, y: i32, b: &Bed) -> Is {
        let p = self.plot(x, y);
        if p.is == Is::Under { if b.from + b.tall > p.lo as i32 { Is::Wall } else { Is::Room } } else { p.is }
    }
    /// Asks everywhere once.
    fn knows(mut self) -> Self {
        let high = self.plots.len() as i32 / self.wide;
        self.known = (0..high * 2).flat_map(|qy| (0..self.wide * 2).map(move |qx| (qx, qy))).map(|(qx, qy)| self.lies(qx, qy)).collect();
        self
    }
    /// How courses run there, as far as that is the same for all of them.
    fn lies(&self, qx: i32, qy: i32) -> Lies {
        let (x, y) = (qx >> 1, qy >> 1);
        if self.plot(x, y).style() != self.n || !matches!(self.plot(x, y).is, Is::Wall | Is::Under) { return Lies::Not; }
        if [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| self.plot(x + d.0, y + d.1).is == Is::Under) { return Lies::Asks; }
        match [false, true].map(|odd| self.runs(qx, qy, &Bed { lift: 0, nth: 0, of: 1, from: 0, tall: 1, odd })) { [Some(a), Some(b)] if a == b => Lies::Along(a as u8), _ => Lies::Turns }
    }
    /// Which way a course runs in a quarter of a tile: along the face there is, and round a corner by turns. None: no wall of ours.
    fn runs(&self, qx: i32, qy: i32, b: &Bed) -> Option<usize> {
        if !self.known.is_empty() {
            if qx < 0 || qy < 0 || qx >= self.wide * 2 { return None; }
            match self.known.get((qy * self.wide * 2 + qx) as usize) { None | Some(Lies::Not) => return None, Some(Lies::Along(a)) => return Some(*a as usize), Some(Lies::Turns) => return Some(b.odd as usize), Some(Lies::Asks) => {} }
        }
        let (x, y) = (qx >> 1, qy >> 1);
        if self.plot(x, y).style() != self.n || self.is(x, y, b) != Is::Wall { return None; }
        let room = |d: (i32, i32)| self.is(x + d.0, y + d.1, b) == Is::Room;
        let (dx, dy) = ((qx & 1) * 2 - 1, (qy & 1) * 2 - 1);
        let (mut ew, mut ns) = (room((dx, 0)), room((0, dy)));
        if !ew && !ns { (ew, ns) = (room((-dx, 0)), room((0, -dy))); }
        Some(if ew == ns { b.odd as usize } else { ew as usize })
    }
    #[inline]
    fn on(&self, l: Line, p: i32, b: &Bed) -> bool { self.runs(if l.a == 0 { p } else { l.row }, if l.a == 0 { l.row } else { p }, b) == Some(l.a) }
    /// The tile that so many stones' depths along a line is in.
    fn tile(l: Line, p: i32) -> (i32, i32) { if l.a == 0 { (p >> 1, l.row >> 1) } else { (l.row >> 1, p >> 1) } }

    /// The stone two courses high in a place of two tiles: well inside it, so that it never meets another. And in which course it stands.
    fn jumper(&self, l: Line, lift: i32, place: i32) -> Option<(i32, i32, usize)> {
        if self.way.jump == 0 || within(hash(place, lift, 1, l.seed), 100) >= self.way.jump { return None; }
        let first = self.beds.iter().position(|b| b.lift == lift)?;
        if self.beds[first].of < 2 { return None; }
        let c = first + within(hash(place, lift, 2, l.seed), self.beds[first].of - 1) as usize;
        let (a, b) = (self.beds[c], self.beds[c + 1]);
        let tall = a.tall + b.tall;
        if tall > HIGHEST { return None; }
        let wide = tall * (9 + within(hash(place, lift, 3, l.seed), 8)) / 10;
        let x = place * 48 + self.way.least + within(hash(place, lift, 4, l.seed), 48 - wide - 2 * self.way.least);
        // Every end of either course is far off, and every lintel.
        let clear = |p: i32| [a, b].iter().all(|b| self.on(l, p, b)) && { let t = Self::tile(l, p); self.plot(t.0, t.1).is == Is::Wall };
        ((x - CLEAR).div_euclid(DEEP)..=(x + wide + CLEAR).div_euclid(DEEP)).all(clear).then_some((x, x + wide, c))
    }
    fn jumpers(&self, l: Line, c: usize, from: i32, to: i32) -> impl Iterator<Item = (i32, i32, usize)> {
        let lift = self.beds[c].lift;
        (from.div_euclid(48)..=to.div_euclid(48)).filter_map(move |p| self.jumper(l, lift, p)).filter(move |j| j.2 == c || j.2 + 1 == c)
    }
    /// What is settled before a course is laid: where it ends, its corner stones, lintels, and what is two courses high. No joint
    /// comes between the two ends of any.
    fn settled(&self, l: Line, c: usize, from: i32, to: i32) -> Vec<(i32, i32)> {
        if self.known.is_empty() { return self.settles(l, c, from, to); }
        let key = (l.a, l.row, c);
        if self.had.borrow().ends.get(&key).is_none_or(|h| h.0 > from || h.1 < to) {
            let (from, to) = self.all_along(l, from, to, NEAR * self.beds[c].of);
            let own = (from, to, self.settles(l, c, from, to));
            self.had.borrow_mut().ends.insert(key, own);
        }
        self.had.borrow().ends[&key].2.iter().copied().filter(|e| e.1 >= from - FAR && e.0 <= to + FAR).collect()
    }
    fn all_along(&self, l: Line, from: i32, to: i32, more: i32) -> (i32, i32) {
        let row = self.had.borrow().rows.get(&(l.a, l.row)).copied().unwrap_or((from, to));
        (from.smaller(row.0 - more), to.larger(row.1 + more))
    }
    fn settles(&self, l: Line, c: usize, from: i32, to: i32) -> Vec<(i32, i32)> {
        let b = &self.beds[c];
        let mut all: Vec<(i32, i32)> = self.jumpers(l, c, from - FAR, to + FAR).map(|j| (j.0, j.1)).collect();
        let (first, last) = ((from - FAR).div_euclid(DEEP), (to + FAR).div_euclid(DEEP));
        let mut was = self.on(l, first - 1, b);
        for p in first..=last {
            let is = self.on(l, p, b);
            if is != std::mem::replace(&mut was, is) {
                // Which way the wall lies from here, and whether this is a corner one can see.
                let (at, d) = (p * DEEP, if is { 1 } else { -1 });
                let out = Self::tile(l, if is { p - 1 } else { p });
                let long = (0..5).take_while(|k| self.on(l, if is { p + k } else { p - 1 - k }, b)).count() as i32;
                all.push((at, at));
                if self.is(out.0, out.1, b) == Is::Room {
                    let reach = match long { 0..=2 => continue, 3 if !is => continue, 4 => 2 * DEEP, _ => QUOIN };
                    all.push((at.smaller(at + d * reach), at.larger(at + d * reach)));
                }
            }
            // The first course over a door.
            if !is { continue; }
            let t = Self::tile(l, p);
            let q = self.plot(t.0, t.1);
            if q.is == Is::Under && c > 0 && self.is(t.0, t.1, &self.beds[c - 1]) != Is::Wall {
                let over = |p: i32| { let t = Self::tile(l, p); self.plot(t.0, t.1).is == Is::Under };
                let (mut a, mut z) = (p, p);
                while over(a - 1) && p - a < 6 { a -= 1; }
                while over(z + 1) && z - p < 6 { z += 1; }
                // It lies on the wall at both sides, if they have a course that ends there.
                let rests = if q.lo as i32 == b.from { RESTS } else { 0 };
                all.push((a * DEEP - rests, (z + 1) * DEEP + rests));
            }
        }
        all.sort();
        all.dedup();
        all
    }
    /// Where the stones of a course end, one after the other, at least from `from` to `to`.
    fn joints(&self, l: Line, c: usize, from: i32, to: i32) -> Joints<'_> {
        if self.known.is_empty() { return Joints::Own(self.joins(l, c, from, to)); }
        let key = (l.a, l.row, c);
        if self.had.borrow().joints.get(&key).is_none_or(|h| h.0 > from || h.1 < to) {
            // Whoever lays the courses over it asks further along, one after the other.
            let (from, to) = self.all_along(l, from, to, NEAR * (self.beds[c].of - 1 - self.beds[c].nth));
            let own = (from, to, self.joins(l, c, from, to));
            self.had.borrow_mut().joints.insert(key, own);
        }
        Joints::Row(Ref::map(self.had.borrow(), |had| {
            let all = &had.joints[&key].2;
            &all[all.partition_point(|x| *x < from - PAST)..all.partition_point(|x| *x <= to + PAST)]
        }))
    }
    fn joins(&self, l: Line, c: usize, from: i32, to: i32) -> Vec<i32> {
        let (w, b) = (self.way, self.beds[c]);
        let pitch = match b.tall * w.long { ..120 => 12, ..200 => 16, ..290 => 24, _ => 32 };
        let set = self.settled(l, c, from, to);
        // Brick lies every other course half a stone along.
        let bonded = w.stray < 20;
        let mut near = vec![];
        if !bonded {
            let ends = |near: &mut Vec<i32>, c: usize| for (a, b) in self.settled(l, c, from - NEAR, to + NEAR) { near.push(a); near.push(b); };
            if b.nth > 0 { near = self.joints(l, c - 1, from - NEAR, to + NEAR).own(); } else if c > 0 { ends(&mut near, c - 1); }
            if b.nth + 1 < b.of { ends(&mut near, c + 1); } else if b.nth > 0 && c + 1 < self.beds.len() { near.extend_from_slice(self.joints(l, c + 1, from - NEAR, to + NEAR).slice()); }
        }
        near.sort_unstable();
        let half = pitch * w.stray / 200;
        let range = (from - PAST).div_euclid(pitch)..=(to + PAST).div_euclid(pitch);
        let mut all = Vec::with_capacity(range.size_hint().0 + 2 * set.len());
        let mut previous = None;
        for k in range {
            let mut best = (-1, 0);
            for t in 0..9 {
                let x = k * pitch + if bonded { b.odd as i32 * pitch / 2 } else { pitch / 2 } + within(hash(k, b.lift, t, l.seed ^ (b.nth as u32 + 1) << 8), 2 * half + 1) - half;
                let far = { let k = near.partition_point(|n| *n < x); near[k.max(1) - 1..].iter().take(2).map(|n| (n - x).abs()).min().unwrap_or(99).smaller(w.lap) };
                if far > best.0 { best = (far, x); }
                if far == w.lap { break; }
            }
            let x = best.1;
            // The right of two close joints goes, even when the left was itself discarded.
            if set.iter().all(|(a, b)| x <= a - w.least || x >= b + w.least) && previous.replace(x).is_none_or(|left| x - left >= w.least) { all.push(x); }
        }
        all.extend(set.iter().flat_map(|s| [s.0, s.1]));
        all.sort();
        all.dedup();
        all
    }
    /// The stones of a course of a line that reach into where it goes from `from` to `to`.
    fn course(&self, l: Line, c: usize, from: i32, to: i32, out: &mut Vec<Stone>) {
        let b = self.beds[c];
        let jump: Vec<(i32, i32, usize)> = self.jumpers(l, c, from - 48, to + 48).collect();
        for p in self.joints(l, c, from, to).slice().windows(2).filter(|p| p[1] > from && p[0] < to) {
            let (s, e) = (p[0], p[1]);
            if !self.on(l, (s + e).div_euclid(2 * DEEP), &b) { continue; }
            let (first, (mut lo, mut hi)) = match jump.iter().find(|j| j.0 == s) { Some(j) => (j.2, (self.beds[j.2].from, self.beds[j.2 + 1].from + self.beds[j.2 + 1].tall)), None => (c, (b.from, b.from + b.tall)) };
            // As high and as low as the wall goes in any tile it lies in; over a door no lower than that.
            let (mut low, mut high, mut head) = (i32::MAX, i32::MIN, i32::MIN);
            for q in s.div_euclid(TILE)..=(e - 1).div_euclid(TILE) {
                let t = Self::tile(l, q * 2);
                let p = self.plot(t.0, t.1);
                if p.is == Is::Under { head = head.larger(p.lo as i32); }
                if p.is != Is::Rock { (low, high) = (low.smaller(p.lo as i32), high.larger(p.hi as i32)); }
            }
            (lo, hi) = (lo.larger(low).larger(head), hi.smaller(high));
            if lo >= hi { continue; }
            let at = (s + e).div_euclid(2 * TILE);
            let (x, y) = if l.a == 0 { (at, l.row >> 1) } else { (l.row >> 1, at) };
            let (r, d) = (l.row * DEEP, l.row * DEEP + DEEP);
            let key = (first as u16) << 9 | (l.a as u16) << 8 | ((l.row & 1) as u16) << 7 | (s - at * TILE + 64) as u16;
            let (from, to) = if l.a == 0 { ([s, r, lo], [e, d, hi]) } else { ([r, s, lo], [d, e, hi]) };
            out.push(Stone { x, y, key, from, to, own: hash(s, first as i32, l.row * 2 + l.a as i32, self.seed ^ 0xabc) });
        }
    }
}

/// The builder of each kind of wall there is on a floor. None: nobody has said yet what stands where.
fn mason(f: &Floor, way: u8) -> Mason<'_> { Mason::of(&f.walls.plots, f.w, f.seed ^ f.depth.wrapping_mul(0xc2b2_ae35), way, if f.is_land() { LAND_LIFTS } else { LIFTS }) }
/// Which rows of which courses have stones in a tile, and from where to where each goes there.
fn rows(m: &Mason, x: i32, y: i32, mut to: impl FnMut(usize, Line, i32, i32)) {
    let p = m.plot(x, y);
    let (lo, hi) = (p.lo as i32, p.hi as i32);
    // What lies over the edge into it from a higher or a lower neighbour is there too.
    let (lo, hi) = SIDES.iter().flat_map(|s| [1, 2, 3].map(|k| m.plot(x + k * s.0, y + k * s.1))).filter(|q| matches!(q.is, Is::Wall | Is::Under) && q.style() == p.style()).fold((lo, hi), |a, q| (if p.is == Is::Under { a.0 } else { a.0.smaller(q.lo as i32) }, a.1.larger(q.hi as i32)));
    for (c, b) in m.beds.iter().enumerate() {
        if b.from >= hi || b.from + b.tall <= lo { continue; }
        for a in 0..2 { for r in 0..2 {
            let (row, at) = if a == 0 { (y * 2 + r, x) } else { (x * 2 + r, y) };
            let l = Line { a, row, seed: hash(a as i32, row, 7, m.seed) };
            let (one, two) = (m.on(l, at * 2, b), m.on(l, at * 2 + 1, b));
            if one || two { to(c, l, at * TILE + if one { 0 } else { DEEP }, at * TILE + if two { TILE } else { DEEP }); }
        } }
    }
}
const CAP_KEY: u16 = 0xff00;
pub(crate) fn cap_key(a: usize, b: usize) -> u16 { CAP_KEY + (b * crate::earth::STONES + a) as u16 }
pub fn is_cap(key: u16) -> bool { key >= CAP_KEY }

/// The last course of the surface walls has its own small coping blocks.
fn coping(f: &Floor, x: i32, y: i32, out: &mut Vec<Stone>) {
    if !f.is_land() { return; }
    let Some(all) = f.cap_grains(x, y) else { return };
    let z = f.walls.plots[(y * f.w + x) as usize].hi as i32;
    let wide = TILE / crate::earth::STONES as i32;
    let first = out.len();
    for (b, row) in all.into_iter().enumerate() { for (a, high) in row.into_iter().enumerate() {
        if high <= 0 { continue; }
        let (u, v) = (x * TILE + a as i32 * wide, y * TILE + b as i32 * wide);
        // Long blocks can reach here from a higher part of the wall.
        let low = out[..first].iter().filter(|s| s.from[0] < u + wide && s.to[0] > u && s.from[1] < v + wide && s.to[1] > v)
            .map(|s| s.to[2]).fold(z, Alike::larger);
        if low >= z + high { continue; }
        let key = cap_key(a, b);
        out.push(Stone { x, y, key, from: [u, v, low], to: [u + wide, v + wide, z + high], own: hash(x, y, key as i32, f.seed) });
    } }
}

fn in_order(out: &mut Vec<Stone>) { out.sort_by_key(|s| (s.key, s.y, s.x)); out.dedup(); }
/// Keys above the dungeon's laid courses and below coping. Only bank plots use these keys for rock.
const BANK_KEY: u16 = 0x8000;
pub(crate) fn bank_key(key: u16) -> bool { (BANK_KEY..CAP_KEY).contains(&key) }

/// Keep long stones that cross into the next tile and replace the rear of the local course with native rock.
fn bank(x: i32, y: i32, p: Plot, stones: &mut Vec<Stone>) {
    let Some(side) = p.backing() else { return };
    in_order(stones);
    let (axis, on) = axis(side);
    let low = [x * TILE, y * TILE];
    let edge = low[axis] + DEEP;
    let cell = TILE / crate::tuning::lie::CELLS;
    let first = stones.len();
    let mut next = BANK_KEY;
    for i in 0..first {
        let s = stones[i];
        if (s.x, s.y) != (x, y) || (0..2).any(|k| s.from[k] < low[k] || s.to[k] > low[k] + TILE) { continue; }
        let (mut from, mut to) = (s.from, s.to);
        if on { to[axis] = to[axis].smaller(edge); } else { from[axis] = from[axis].larger(edge); }
        if from[axis] >= to[axis] { continue; }
        debug_assert!(s.key < BANK_KEY);
        if on { stones[i].from[axis] = to[axis]; } else { stones[i].to[axis] = from[axis]; }
        let first = from.map(|a| a.div_euclid(cell));
        let last = to.map(|a| (a - 1).div_euclid(cell));
        for z in first[2]..=last[2] { for y in first[1]..=last[1] { for x in first[0]..=last[0] {
            let at = [x, y, z];
            let from = [0, 1, 2].map(|k| from[k].larger(at[k] * cell));
            let to = [0, 1, 2].map(|k| to[k].smaller((at[k] + 1) * cell));
            stones.push(Stone { key: next, from, to, ..s });
            next += 1;
        } } }
    }
    stones.retain(|s| s.from[axis] < s.to[axis]);
    debug_assert!(next < CAP_KEY);
}
/// Every stone that reaches into a tile, the lowest first, whosever it is.
pub fn stones(f: &Floor, x: i32, y: i32) -> Vec<Stone> {
    let plots = &f.walls.plots;
    let mut out = vec![];
    if plots.len() != f.tiles.len() || x < 0 || y < 0 || x >= f.w || y >= f.h { return out; }
    let p = plots[(y * f.w + x) as usize];
    if !matches!(p.is, Is::Wall | Is::Under) { return out; }
    let m = mason(f, p.style());
    rows(&m, x, y, |c, l, from, to| m.course(l, c, from, to, &mut out));
    bank(x, y, p, &mut out);
    coping(f, x, y, &mut out);
    in_order(&mut out);
    out
}
/// So many rows are laid in one breath.
const ROWS: usize = 64;
/// `stones` of every tile that has any. A row is laid once for all the tiles it goes through, and not once for each.
async fn whole(f: &Floor) -> Found<(i32, i32), Vec<Stone>> {
    let plots = &f.walls.plots;
    if plots.len() != f.tiles.len() { return Found::new(); }
    let mut laid = vec![vec![]; plots.len()];
    for way in 0..WAYS.len() as u8 {
        if !plots.iter().any(|p| p.style() == way && matches!(p.is, Is::Wall | Is::Under)) { continue; }
        let m = mason(f, way).knows();
        // By course and row, where it goes in one tile after the other.
        let mut all = std::collections::BTreeMap::<(usize, usize, i32), (Line, Vec<(i32, i32)>)>::new();
        for (i, _) in plots.iter().enumerate().filter(|(_, p)| p.style() == way && matches!(p.is, Is::Wall | Is::Under)) {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            rows(&m, x, y, |c, l, from, to| all.entry((c, l.a, l.row)).or_insert((l, vec![])).1.push((from, to)));
        }
        for ((_, a, row), (_, parts)) in &all {
            let (from, to) = (parts[0].0, parts[parts.len() - 1].1);
            m.had.borrow_mut().rows.entry((*a, *row)).and_modify(|r| *r = (r.0.smaller(from), r.1.larger(to))).or_insert((from, to));
        }
        for (n, ((c, ..), (l, parts))) in all.into_iter().enumerate() {
            if n % ROWS == 0 { breath().await; }
            // They come one after the other, and so do the tiles.
            let mut row = vec![];
            m.course(l, c, parts[0].0, parts[parts.len() - 1].1, &mut row);
            for (from, to) in parts {
                let at = from.div_euclid(TILE);
                let tile = if l.a == 0 { (at, l.row >> 1) } else { (l.row >> 1, at) };
                let first = row.partition_point(|s| s.to[l.a] <= from);
                laid[(tile.1 * f.w + tile.0) as usize].extend(row[first..].iter().take_while(|s| s.from[l.a] < to));
            }
        }
    }
    if f.is_land() {
        for (i, _) in plots.iter().enumerate().filter(|(_, p)| p.is == Is::Wall) {
            coping(f, i as i32 % f.w, i as i32 / f.w, &mut laid[i]);
        }
    }
    laid.into_iter().enumerate().filter(|l| !l.1.is_empty()).map(|(i, mut own)| {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        bank(x, y, plots[i], &mut own);
        in_order(&mut own);
        ((x, y), own)
    }).collect()
}

/// Which way a side looks: 0 along east and west, 1 along south and north, 2 up and down; and whether to more, or to less.
pub fn axis(side: usize) -> (usize, bool) { match side { 0..4 => (if SIDES[side].0 != 0 { 0 } else { 1 }, SIDES[side].0 + SIDES[side].1 > 0), s => (2, s == 4) } }

/// What a stone meets on one of its six sides (the four `SIDES`, up, down): another, or whatever is there that nobody laid; and
/// the flat box between the two.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Meet { pub side: u8, pub to: Option<(i32, i32, u16)>, pub from: [i32; 3], pub upto: [i32; 3] }
impl Meet { pub fn area(&self) -> i32 { let k = axis(self.side as usize).0; (0..3).filter(|i| *i != k).map(|i| self.upto[i] - self.from[i]).product() } }

/// The stones of a floor for whoever asks about many tiles at once: each is laid out once.
pub struct Yard<'a> { pub f: &'a Floor, pub laid: Laid }
/// The stones that reach into each tile somebody has asked about.
pub type Laid = Found<(i32, i32), Vec<Stone>>;
impl<'a> Yard<'a> {
    pub fn new(f: &'a Floor) -> Yard<'a> { Yard { f, laid: Default::default() } }
    /// The same with what somebody has laid out before, of the same floor with the same plots.
    pub fn with(f: &'a Floor, laid: Laid) -> Yard<'a> { Yard { f, laid } }
    /// The same with every wall of the floor laid at once, each row from end to end: for whoever asks about most of them.
    pub fn whole(f: &'a Floor) -> Yard<'a> { slow::now(Yard::lay(f)) }
    /// The same, for whoever has to stop part-way.
    pub async fn lay(f: &'a Floor) -> Yard<'a> { Yard { f, laid: whole(f).await } }
    /// Every stone that reaches into a tile.
    pub fn reach(&mut self, x: i32, y: i32) -> &[Stone] { let f = self.f; self.laid.entry((x, y)).or_insert_with(|| stones(f, x, y)) }
    /// All that a stone meets, side by side: together as large as its six sides.
    pub fn meets(&mut self, s: &Stone) -> Vec<Meet> {
        let mut out = vec![];
        for side in 0..6 {
            let ((k, on), (mut from, mut upto)) = (axis(side), (s.from, s.to));
            let at = if on { s.to[k] } else { s.from[k] };
            (from[k], upto[k]) = (at, at);
            // What of that side nobody has spoken for.
            let mut left = vec![(from, upto)];
            // The tiles just beyond it.
            let mut beyond = *s;
            if k < 2 { (beyond.from[k], beyond.to[k]) = if on { (at, at + 1) } else { (at - 1, at) }; }
            for (x, y) in beyond.tiles() { for o in self.reach(x, y) {
                if (if on { o.from[k] } else { o.to[k] }) != at || (o.x, o.y, o.key) == (s.x, s.y, s.key) { continue; }
                let (mut a, mut b) = ([0, 1, 2].map(|i| s.from[i].larger(o.from[i])), [0, 1, 2].map(|i| s.to[i].smaller(o.to[i])));
                (a[k], b[k]) = (at, at);
                let to = Some((o.x, o.y, o.key));
                if (0..3).any(|i| i != k && a[i] >= b[i]) || out.iter().any(|m: &Meet| m.side as usize == side && m.to == to) { continue; }
                out.push(Meet { side: side as u8, to, from: a, upto: b });
                left = left.into_iter().flat_map(|l| without(l, (a, b), k)).collect();
            } }
            // Tile by tile, for there may be a room beside the one and rock beside the next.
            for l in left { for (a, b) in by_tile(l, k) { out.push(Meet { side: side as u8, to: None, from: a, upto: b }); } }
        }
        out
    }
}
/// A box as thin as nothing one way, from here to there.
pub type Flat = ([i32; 3], [i32; 3]);
/// Subtracts a solid box from a set of disjoint boxes, keeping all the remaining volume.
pub(crate) fn cut_box(boxes: &mut Vec<Flat>, (lo, hi): Flat) {
    let mut k = 0;
    while k < boxes.len() {
        let (mut a, mut b) = boxes[k];
        if (0..3).any(|j| b[j] <= lo[j] || a[j] >= hi[j]) { k += 1; continue; }
        boxes.swap_remove(k);
        for j in 0..3 {
            if a[j] < lo[j] {
                let mut end = b;
                end[j] = lo[j];
                boxes.push((a, end));
                a[j] = lo[j];
            }
            if b[j] > hi[j] {
                let mut start = a;
                start[j] = hi[j];
                boxes.push((start, b));
                b[j] = hi[j];
            }
        }
    }
}
/// What is left of one, which is thin along `k`, when another is taken out of it.
pub fn without((mut from, mut upto): Flat, (a, b): Flat, k: usize) -> Vec<Flat> {
    if (0..3).any(|i| i != k && (a[i] >= upto[i] || b[i] <= from[i])) { return vec![(from, upto)]; }
    let mut out = vec![];
    for i in (0..3).filter(|i| *i != k) {
        if a[i] > from[i] { let mut u = upto; u[i] = a[i]; out.push((from, u)); from[i] = a[i]; }
        if b[i] < upto[i] { let mut d = from; d[i] = b[i]; out.push((d, upto)); upto[i] = b[i]; }
    }
    out
}
pub(crate) fn by_tile(l: Flat, k: usize) -> Vec<Flat> {
    let mut all = vec![l];
    for i in (0..2).filter(|i| *i != k) {
        all = all.into_iter().flat_map(|(from, upto)| (from[i].div_euclid(TILE)..=(upto[i] - 1).div_euclid(TILE)).map(move |t| { let (mut a, mut b) = (from, upto); (a[i], b[i]) = (a[i].larger(t * TILE), b[i].smaller(t * TILE + TILE)); (a, b) })).collect();
    }
    all
}
