//! Floors and roofs of built rooms, stone by stone and board by board: flags of unlike sizes on the ground, or boards nailed to bearers, and
//! overhead slabs or boards that lie from beam to beam, or stone ribs where the masons were fine. Any tile can be asked by itself and tells the same stones as the whole room would, so none is kept until somebody
//! touches it. Whole numbers only: lengths in grains, how far a face is up or down in quarters of one.
//!
//! The finish of a face is for the eye and for what is spilt. A cut into it also changes the occupied volume and local surface height.
//! What bears the roof is `frame`'s business.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::heights::Steps;
use crate::map::{Biome, Floor, Room, RoomKind, ThingKind, Tile, holds_roof};
use crate::place::{Purpose, Shape};
use crate::courses::{course, no_wood, roofed};
use crate::tuning::paving::*;
use gem_matter::Stuff;
use gem_matter::blocks::{self, One, PART, Sort};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Grains to a tile.
pub const TILE: i32 = 24;
/// The limit of a pocket in flooring or a roof that carries a room. Courtyard flag columns can come out down to the soil.
pub(crate) const CHIP_DEPTH: i32 = 3;
/// Depth of the local backing cuts before excavating the tile as a whole.
const BACKING_CUT: i32 = 6;
pub(crate) const YARD_CUT_DEPTH: i32 = THICK.1 + BACKING_CUT;
/// The tiles are taken two by two, and every two have a joint all along their edge.
const LIFT: i32 = TILE * 2;

/// How whoever built a room roofed it: slabs on joists of wood; slabs on ribs of stone, wedge by wedge; or ribs both ways, held together by
/// a boss where they cross, and slabs in between.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Joists, Ribs, Vault }
/// Which way round a stone is cut: evenly, as a flag or slab; along the first or the second side of the plan, as what bears the others; or round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut { Flat, Along(u8), Boss }

/// How a flag has fared: a thin one cracks where feet go, or where it is long, and what is soft too crumbles and is swept away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Still { Whole, Cracked, Gone, /// It is held by nothing: it lies in a wide black gap, a tile by itself, sags, is darker than any that lies on something, and is cracked across. Then it is in pieces.
    Loose, Broken }

/// One stone or beam: from where to where on the plan, in grains of the floor. `up` is how far its face is over the level of the place,
/// less than nothing being sunk; for what is overhead, how far it hangs under the roof.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bed { pub from: [i32; 2], pub to: [i32; 2], pub up: i32, /// How much of `up` feet have taken; what is worn is round at the edges too.
    pub worn: i32, pub thick: i32, pub of: Stuff, pub beam: bool, pub cut: Cut, pub still: Still, /// Which side of the plan its length is along, if it is of wood.
    pub along: u8, /// Rain comes down on it, and has for as long as it has lain there.
    pub open: bool,
    /// What it is off the shelf, if it is from there.
    pub sort: Option<Sort>,
    /// It is this one, whichever tile was asked: no two on a floor have the same.
    pub id: u32 }
impl Bed {
    pub fn holds(&self, u: i32, v: i32) -> bool { u >= self.from[0] && u < self.to[0] && v >= self.from[1] && v < self.to[1] }
    /// Which one of its sort it is.
    pub fn one(&self) -> Option<One> {
        let (k, long) = (self.along as usize, |k: usize| (self.to[k] - self.from[k]) * PART);
        self.sort.map(|s| s.one(self.id, [self.from[0], self.from[1], 0], Some([long(k), long(1 - k), self.thick * PART])))
    }
}
/// What is seen of one grain: how high its face is in quarters, of what it is, and whose. None: a joint. Its colour is its stuff's; whatever
/// else one sees of it is its height.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grain { pub high: i8, /// How light or dark the rock is there, in quarters of a step: see `rock`.
    pub tone: i8, pub of: Option<(u32, Stuff)> }
pub(crate) const GAP: Grain = Grain { high: -JOINT as i8, tone: 0, of: None };
/// A joint with nothing in it any more.
pub const OPEN: Grain = Grain { high: -PARTED as i8, tone: 0, of: None };
/// Where a round stone is not, and one sees past it.
const NOTHING: Grain = Grain { high: i8::MIN, tone: 0, of: None };

pub(crate) fn hash(a: i32, b: i32, c: i32, salt: u32) -> u32 {
    let mut x = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77).rotate_left(9) ^ (c as u32).wrapping_mul(0xc2b2_ae3d).rotate_left(17) ^ salt.wrapping_mul(0x27d4_eb2f);
    x = (x ^ x >> 15).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ x >> 12).wrapping_mul(0x297a_2d39);
    x ^ x >> 15
}
pub(crate) fn within(k: u32, n: i32) -> i32 { (((k >> 8) as u64 * n as u64) >> 24) as i32 }

/// What was built where it stands, and is walked round.
fn in_the_way(k: ThingKind) -> bool {
    use ThingKind::*;
    matches!(k, Pillar | Post | Statue | Table | Stand | Font | Lectern | Plinth | Forge | Anvil | Cauldron | Brazier)
}

/// Whose floor it is, and which way it was laid: rows go along the longer side. Everything in here has the row's way first.
pub struct Lay<'a> { f: &'a Floor, room: Option<usize>, turned: bool, pub(crate) salt: u32, roof: bool, bearers: bool, way: Way, /// Whose way of building it is.
    pub(crate) look: Biome, /// The ways from each doorway to every other, from corner to corner, in grains of the floor, for that is where feet go.
    ways: std::cell::OnceCell<Vec<Vec<[i32; 2]>>>, /// Where beams go from what holds the roof, by the middle of their tiles.
    posts: Vec<[i32; 2]>, /// What `level` said of each tile of the floor, for it is asked over and over: 0 not yet, 1 none, and else 2 with the level over it.
    known: Vec<std::cell::Cell<i64>>, /// The tiles whose stone is held by nothing, and whether it is cracked.
    loose: std::cell::OnceCell<Vec<(usize, bool)>> }

impl<'a> Lay<'a> {
    fn of(f: &'a Floor, x: i32, y: i32, roof: bool, bearers: bool) -> Option<Lay<'a>> {
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return None; }
        let i = (y * f.w + x) as usize;
        if f.is_land() && (f.soil.get(i) != Some(&crate::land::Soil::Built) || !f.tiles[i].open() || roof && f.roof_was(i) >= crate::land::SKY) { return None; }
        let Ok(room) = usize::try_from(f.room_at[i]) else {
            // Nobody's room: a passage, and its rows go along it.
            let look = f.near_at(i);
            if !LAID.contains(&look) { return None; }
            let fine = f.depth >= DEEP && look != Biome::Timber || no_wood(look);
            let lay = Lay { f, room: None, turned: f.goes_down(x, y)?, salt: f.seed ^ f.depth << 24 ^ 0xffff00 ^ roof as u32, roof, bearers, way: if fine { Way::Ribs } else { Way::Joists }, look, ways: Default::default(), loose: Default::default(), posts: vec![], known: vec![Default::default(); f.tiles.len()] };
            return lay.level(lay.turn([x, y])).is_some().then_some(lay);
        };
        let m = f.rooms.get(room)?;
        if !LAID.contains(&m.biome) || f.site(room).shape == Shape::Cave { return None; }
        let mut lay = Lay { f, room: Some(room), turned: m.h > m.w, salt: f.seed ^ f.depth << 24 ^ (room as u32) << 8 ^ roof as u32, roof, bearers, way: Way::Joists, look: m.biome, ways: Default::default(), loose: Default::default(), posts: vec![], known: vec![Default::default(); f.tiles.len()] };
        if roof {
            lay.way = f.roof_way(room);
            // The same that `frame` counts, gone or not: a beam stays when its pillar is cut.
            lay.posts = f.things.iter().filter(|t| holds_roof(t.kind) && f.room_at[f.idx(t.x, t.y)] == room as i16).map(|t| lay.turn([t.x as i32, t.y as i32])).collect();
        }
        lay.level(lay.turn([x, y])).is_some().then_some(lay)
    }
    /// The stones that reach over a tile, and what one sees of them. None for one of another room.
    pub fn beds(&self, x: i32, y: i32) -> Vec<Bed> { let t = self.turn([x, y]); if self.level(t).is_none() { vec![] } else if self.roof { self.overhead(t) } else { self.floor(t) } }
    pub fn seen(&self, x: i32, y: i32) -> Vec<Grain> { page(self, &self.beds(x, y), x, y, &|_| 0) }
    /// The same where joints stand open, by how far over each tile. A slab comes loose as a whole, and as far as where it is loosest.
    pub fn seen_parted(&self, x: i32, y: i32, open: &dyn Fn(i32, i32) -> i32) -> Vec<Grain> {
        page(self, &self.beds(x, y), x, y, &|b| {
            let over = |k: usize| b.from[k].div_euclid(TILE)..=(b.to[k] - 1).div_euclid(TILE);
            if b.cut == Cut::Flat { over(1).flat_map(|y| over(0).map(move |x| open(x, y))).max().unwrap_or(0) } else { 0 }
        })
    }
    /// Whose way of building it is.
    pub fn look(&self) -> Biome { self.look }
    /// Whether a tile was laid by whoever laid this.
    pub fn has(&self, x: i32, y: i32) -> bool { self.level(self.turn([x, y])).is_some() }
    /// For whoever comes back to one again and again: where feet go, as `ways` told it the first time.
    pub fn knowing(self, ways: Vec<Vec<[i32; 2]>>) -> Lay<'a> { Lay { ways: ways.into(), ..self } }
    /// How feet go here. Worked out when somebody first asks.
    pub fn ways(&self) -> &[Vec<[i32; 2]>] {
        self.ways.get_or_init(|| {
            let (Some(room), false) = (self.room, self.roof) else { return vec![] };
            let m = &self.f.rooms[room];
            // A doorway stands in the wall or just inside it; the far end of a passage is another room's.
            let by = |x: f32, y: f32| x > m.x as f32 - 1. && y > m.y as f32 - 1. && x < (m.x + m.w) as f32 + 1. && y < (m.y + m.h) as f32 + 1.;
            let doors: Vec<[i32; 2]> = self.f.doors.iter().filter(|d| d.room == room || d.other == room).map(|d| d.center()).filter(|c| by(c.0, c.1)).map(|c| [(c.0 * TILE as f32) as i32, (c.1 * TILE as f32) as i32]).collect();
            self.walked(m, &doors)
        })
    }
    /// Which side of the plan the slabs of the roof go along, from joist to joist.
    pub fn across(&self) -> usize { self.turned as usize }
    fn turn(&self, p: [i32; 2]) -> [i32; 2] { if self.turned { [p[1], p[0]] } else { p } }
    /// How high the floor or the roof of a tile is, and which way steps go up in it, all in one number; if it is one of this room's and was laid. Stones lie on
    /// one level only.
    pub(crate) fn level(&self, t: [i32; 2]) -> Option<i32> {
        let ([x, y], f) = (self.turn(t), self.f);
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return None; }
        let i = (y * f.w + x) as usize;
        match self.known[i].get() { 0 => {} 1 => return None, k => return Some((k >> 2) as i32) }
        // A grate has its own frame, and whatever else is laid there ends at it.
        let l = self.level_at(x, y, i).map(|l| l * 2 + (!self.roof && self.grated(t, |t| self.even(t))) as i32);
        self.known[i].set(l.map_or(1, |l| (l as i64) << 2 | 2));
        l
    }
    fn even(&self, t: [i32; 2]) -> Option<i32> {
        let ([x, y], f) = (self.turn(t), self.f);
        if x < 0 || y < 0 || x >= f.w || y >= f.h { return None; }
        let i = (y * f.w + x) as usize;
        self.level_at(x, y, i).filter(|_| f.steps_in(i).is_none())
    }
    /// Whether a grate is let in there.
    pub(crate) fn grate(&self, t: [i32; 2]) -> bool { self.level(t).is_some_and(|l| l & 1 == 1) }
    fn level_at(&self, x: i32, y: i32, i: usize) -> Option<i32> {
        let f = self.f;
        match self.room { Some(r) => if f.room_at[i] != r as i16 { return None; }, None => if f.goes_down(x, y) != Some(self.turned) { return None; } }
        if !f.tiles[i].open() || f.soil.get(i).is_some_and(|s| *s != crate::land::Soil::Built) || f.walls.at(x, y).is_some() { return None; }
        if !self.roof && f.walls.paving_gone(i) { return None; }
        if !self.bearers && (if self.roof { &f.roof_holes } else { &f.floor_holes }).binary_search(&i).is_ok() { return None; }
        if self.room.is_none() && f.near_at(i) != self.look { return None; }
        if self.roof {
            let roof = f.roof_was(i);
            return (!f.is_land() || roof < crate::land::SKY).then(|| (roof * 96.).round() as i32);
        }
        // One that is held by nothing goes into no other's row, nor two of them into one.
        let apart = if self.loose(i).is_some() { (1 + ((x + y) & 1)) << 28 } else { 0 };
        (f.tiles[i] == Tile::Floor).then(|| (f.ground[i] * 96.).round() as i32 * 256 + f.steps_in(i).map_or(0, |s| s.byte() as i32) + apart)
    }

    fn loose(&self, i: usize) -> Option<bool> {
        let all = self.loose.get_or_init(|| self.f.things.iter().filter_map(|t| crate::ground::loose(t).map(|c| (self.f.idx(t.x, t.y), c))).collect());
        all.iter().find(|l| l.0 == i).map(|l| l.1)
    }
    /// Where a row begins, how broad it is, and how many there are in its two tiles.
    fn row(&self, lift: i32, i: i32) -> (i32, i32, i32) {
        let all = ROWS[within(hash(lift, 0, 0, self.salt ^ 0x51), ROWS.len() as i32) as usize];
        (lift * LIFT + all[..i as usize].iter().sum::<i32>(), all[i as usize], all.len() as i32)
    }
    /// The joints across a row, one for every pitch, so that each is known without the others. The first row of two tiles is laid blind,
    /// the next keeps off the joints beside it, and the last off those on both sides.
    fn joint(&self, lift: i32, i: i32, k: i32) -> i32 {
        let (_, broad, n) = self.row(lift, i);
        let (pitch, stray) = Self::pitch(broad);
        let mut beside: Vec<i32> = vec![];
        let mut next = |lift: i32, i: i32| { let p = Self::pitch(self.row(lift, i).1).0; for j in (k * pitch - LIFT).div_euclid(p)..=((k + 1) * pitch + LIFT).div_euclid(p) { beside.push(self.joint(lift, i, j)); } };
        if i > 0 { next(lift, i - 1); if i == n - 1 { next(lift + 1, 0); } }
        let mut best = (-1, 0);
        for t in 0..TRIES {
            let at = k * pitch + pitch / 2 + within(hash(k, lift * 8 + i, t, self.salt), 2 * stray + 1) - stray;
            let far = beside.iter().map(|b| (b - at).abs()).min().unwrap_or(LAP).smaller(LAP);
            if far > best.0 { best = (far, at); }
            if far == LAP { break; }
        }
        best.1
    }
    /// How far joints are apart, and how far each may stray, so that no flag is shorter than `LEAST`.
    fn pitch(broad: i32) -> (i32, i32) { let p = broad + LONGER; (p, (p - LEAST) / 2) }
    /// The flags of a row that reach over a tile. A joint that would come close to a wall or a kerb is laid along it, for no mason leaves a
    /// sliver there.
    fn flags(&self, lift: i32, i: i32, x: i32, ys: (i32, i32)) -> Vec<(i32, i32)> {
        let pitch = Self::pitch(self.row(lift, i).1).0;
        let edge = |b: i32| (ys.0..=ys.1).any(|y| self.flag_level([b - 1, y]) != self.flag_level([b, y]));
        let laid = |at: i32| { let b = (at + TILE / 2).div_euclid(TILE); if (at - b * TILE).abs() < SLIVER && edge(b) { b * TILE } else { at } };
        let mut all: Vec<i32> = (((x - 2) * TILE).div_euclid(pitch)..=((x + 3) * TILE).div_euclid(pitch)).map(|k| laid(self.joint(lift, i, k))).collect();
        all.dedup();
        all.windows(2).filter(|p| p[1] > x * TILE && p[0] < (x + 1) * TILE).map(|p| (p[0], p[1])).collect()
    }
    /// The original courses still define the size of flags beside a cut.
    fn flag_level(&self, t: [i32; 2]) -> Option<i32> {
        let [x, y] = self.turn(t);
        if self.room == Some(crate::land::Spot::Yard as usize) && self.f.is_country() && self.f.inside(x, y) {
            let i = (y * self.f.w + x) as usize;
            if self.f.yard_backing(i) || self.f.yard_surface(i) && self.f.floor_hole(i) {
                return Some((crate::land::YARD_H * 96.).round() as i32 * 256);
            }
        }
        self.level(t)
    }

    /// What of a stone lies on this tile's level: all of it that is not cut off by a wall or a kerb. If that is not square, each row of tiles has its own piece.
    pub(crate) fn cut(&self, from: [i32; 2], to: [i32; 2], t: [i32; 2]) -> Option<([i32; 2], [i32; 2])> {
        self.cut_at_level(from, to, t, |q| self.level(q))
    }

    fn cut_at_level(&self, from: [i32; 2], to: [i32; 2], t: [i32; 2], level: impl Fn([i32; 2]) -> Option<i32>) -> Option<([i32; 2], [i32; 2])> {
        let own = level(t)?;
        let (x0, x1, y0, y1) = (from[0].div_euclid(TILE), (to[0] - 1).div_euclid(TILE), from[1].div_euclid(TILE), (to[1] - 1).div_euclid(TILE));
        let run = |y: i32| -> Option<(i32, i32)> {
            (level([t[0], y]) == Some(own)).then(|| {
                let a = (x0..=t[0]).rev().take_while(|x| level([*x, y]) == Some(own)).last().unwrap_or(t[0]);
                let b = (t[0]..=x1).take_while(|x| level([*x, y]) == Some(own)).last().unwrap_or(t[0]);
                (a, b)
            })
        };
        let mine = run(t[1])?;
        let (mut top, mut low) = (t[1], t[1]);
        while top > y0 && run(top - 1) == Some(mine) { top -= 1; }
        while low < y1 && run(low + 1) == Some(mine) { low += 1; }
        Some(([from[0].larger(mine.0 * TILE), from[1].larger(top * TILE)], [to[0].smaller((mine.1 + 1) * TILE), to[1].smaller((low + 1) * TILE)]))
    }
    pub(crate) fn bed(&self, (from, to): ([i32; 2], [i32; 2]), up: impl Fn(u32) -> i32, thick: i32, of: Stuff, cut: Cut) -> Bed {
        let beam = cut != Cut::Flat;
        let (a, b) = (self.turn(from), self.turn(to));
        let id = (beam as u32) << 31 | matches!(cut, Cut::Along(1)) as u32 * (1 << 30) | (a[1] as u32) << 15 | a[0] as u32;
        let (laid, worn) = (up(hash(a[0], a[1], 0, self.salt)), if self.roof || beam { 0 } else { self.worn([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]) });
        let open = self.f.is_land() && !self.roof && !beam;
        // Whoever lays a yard lays it more nearly even than a cellar, for carts go over it.
        let up = if open { laid / 2 - worn } else { laid - worn }.larger(-LOW);
        let cut = match cut { Cut::Along(k) if self.turned => Cut::Along(1 - k), c => c };
        let (long, short) = ((b[0] - a[0]).larger(b[1] - a[1]), (b[0] - a[0]).smaller(b[1] - a[1]));
        let thin = !self.roof && !beam && thick == THICK.0;
        let soft = rock(within(hash(id as i32, 7, 0, 95), QUARRY));
        let wood = self.look == Biome::Timber && !self.roof && !beam;
        let sort = (of == Stuff::Wood && !beam).then_some(Sort::Board);
        let still = if wood { rots(hash(id as i32, 8, 0, 95), worn, long) } else { match thin && (worn > 0 || long * 10 > short * SLENDER) { true if worn > 0 && soft <= CRUMBLES => Still::Gone, true if soft < 1 => Still::Cracked, _ => Still::Whole } };
        Bed { from: a, to: b, up, worn, thick, of, beam, cut, still, open, sort, along: self.turned as u8, id }
    }

    /// How far a flag was laid up or down. Most are nearly even.
    fn lies(whim: u32) -> i32 { lay_out(OUT, whim) }
    /// How much feet have taken off a flag: the more ways lead over it, of all there are, the more.
    fn worn(&self, mid: [i32; 2]) -> i32 {
        // In a passage they keep off the walls.
        if self.room.is_none() {
            let free = |r: i32| [(r, 0), (-r, 0), (0, r), (0, -r)].iter().all(|o| self.f.goes_down((mid[0] + o.0).div_euclid(TILE), (mid[1] + o.1).div_euclid(TILE)).is_some());
            return MIDDLE.iter().filter(|r| free(**r)).count() as i32;
        }
        let near = |w: &Vec<[i32; 2]>| w.windows(2).any(|l| off(l[0], l[1], mid[0], mid[1]) < (TRACK * TRACK) as i64);
        let over = self.ways().iter().filter(|w| near(w)).count() * 100;
        WORN.iter().filter(|share| over > 0 && over >= self.ways().len() * **share).count() as i32
    }
    /// Whether a beam goes that way over a tile: there is roof all the way from it to a pillar in line with it.
    fn beamed(&self, t: [i32; 2], along: usize) -> bool {
        self.posts.iter().filter(|p| p[1 - along] == t[1 - along]).any(|p| (p[along].smaller(t[along])..=p[along].larger(t[along])).all(|k| { let mut q = t; q[along] = k; self.level(q).is_some() }))
    }
    /// The steps in a tile, each of a few long stones that go across the flight.
    fn steps(&self, t: [i32; 2], s: Steps) -> Vec<Bed> {
        // In rows' way: up is along it or across.
        let up = (s.up >= 2) as usize ^ self.turned as usize;
        let run = 1 - up;
        let edge = |b: i32| { let q = |k: i32| { let mut q = t; q[run] = k; self.level(q) }; q(b - 1) != q(b) };
        let mut all = vec![];
        for k in 0..s.n as i32 {
            let (a, b) = (t[up] * TILE + k * TILE / s.n as i32, t[up] * TILE + (k + 1) * TILE / s.n as i32);
            let joint = |j: i32| {
                let at = j * TREAD + within(hash(j, a, up as i32, self.salt ^ 0x54), 2 * TREAD_STRAY + 1) - TREAD_STRAY;
                let e = (at + TILE / 2).div_euclid(TILE);
                if (at - e * TILE).abs() < SLIVER && edge(e) { e * TILE } else { at }
            };
            let mut ends: Vec<i32> = ((t[run] * TILE).div_euclid(TREAD) - 2..=((t[run] + 1) * TILE).div_euclid(TREAD) + 2).map(joint).collect();
            ends.dedup();
            for e in ends.windows(2).filter(|e| e[1] > t[run] * TILE && e[0] < (t[run] + 1) * TILE) {
                let (mut from, mut to) = ([a; 2], [b; 2]);
                (from[run], to[run]) = (e[0], e[1]);
                if let Some(cut) = self.cut(from, to, t) { all.push(self.bed(cut, |whim| Self::lies(whim).min(0), THICK.1, if self.look == Biome::Timber { Stuff::Wood } else { Stuff::Stone }, Cut::Flat)); }
            }
        }
        all
    }
    fn floor(&self, t: [i32; 2]) -> Vec<Bed> {
        let at = self.turn(t);
        if let Some(s) = self.f.steps_in((at[1] * self.f.w + at[0]) as usize) { return self.steps(t, s); }
        if let Some(cracked) = self.loose((at[1] * self.f.w + at[0]) as usize) {
            let hangs = |up: i32| (up.smaller(0) - HANGS).larger(-LOW + DROPS);
            let still = if cracked { Still::Broken } else { Still::Loose };
            // Of a wooden floor it is the ends of a few boards, and the bearers under them are gone; of one laid in courses, what lies there of them.
            if self.look == Biome::Timber { return self.boards(t).into_iter().filter(|b| !b.beam).map(|b| Bed { up: hangs(b.up), still, ..b }).collect(); }
            if let Some(c) = course(self.look) { return self.coursed(t, c).into_iter().map(|b| Bed { up: hangs(b.up), still, ..b }).collect(); }
            let own = self.bed((t.map(|k| k * TILE), t.map(|k| (k + 1) * TILE)), |whim| hangs(Self::lies(whim)), THICK.0, Stuff::Stone, Cut::Flat);
            return vec![Bed { still, ..own }];
        }
        if self.look == Biome::Timber { return self.boards(t); }
        if let Some(c) = course(self.look) { return self.coursed(t, c); }
        let lift = t[1].div_euclid(2);
        let mut all = vec![];
        for i in 0..self.row(lift, 0).2 {
            let (v, broad, _) = self.row(lift, i);
            if v + broad <= t[1] * TILE || v >= (t[1] + 1) * TILE { continue; }
            for (a, b) in self.flags(lift, i, t[0], (v.div_euclid(TILE), (v + broad - 1).div_euclid(TILE))) {
                let Some(cut) = self.cut([a, v], [b, v + broad], t) else { continue };
                let original = if self.f.is_country() && self.room == Some(crate::land::Spot::Yard as usize) {
                    self.cut_at_level([a, v], [b, v + broad], t, |q| self.flag_level(q)).unwrap_or(cut)
                } else { cut };
                let mut bed = self.bed(original, Self::lies, THICK.0 + within(hash(a, v, 7, self.salt), THICK.1 - THICK.0 + 1), Stuff::Stone, Cut::Flat);
                let (from, to) = (self.turn(cut.0), self.turn(cut.1));
                (bed.from, bed.to, bed.id) = (from, to, (from[1] as u32) << 15 | from[0] as u32);
                all.push(bed);
            }
        }
        all
    }
    /// Boards go along the rows, each nailed to every bearer it crosses, and end on one. No two that lie side by side end on the same: so each row has its
    /// joints one bearer to one side of those beside it, and the rows of two tiles come out where those of the next two begin.
    fn boards(&self, t: [i32; 2]) -> Vec<Bed> {
        let lift = t[1].div_euclid(2);
        let die = |a: i32, b: i32, n: i32| within(hash(a, b, 0, self.salt ^ 0x55), n);
        let rows = BOARDS[die(lift, 0, BOARDS.len() as i32) as usize];
        let n = rows.len() as i32;
        let first = |lift: i32| die(lift, 1, TURNS);
        // So many of the steps go one way and the others back.
        let on = (0..=n).map(|k| (k + die(lift, 2, n + 1)) % (n + 1)).find(|k| (2 * k - n - first(lift + 1) + first(lift)).rem_euclid(TURNS) == 0).unwrap_or(n);
        let step = |k: i32| if (0..n).filter(|j| (die(lift, 8 + j, 1 << 16), *j) < (die(lift, 8 + k, 1 << 16), k)).count() < on as usize { 1 } else { -1 };
        let (mut all, mut v) = (vec![], lift * LIFT);
        for (i, broad) in rows.iter().enumerate() {
            let i = i as i32;
            if v + broad > t[1] * TILE && v < (t[1] + 1) * TILE {
                let from = first(lift) + (0..i).map(step).sum::<i32>();
                let ends = |x: i32| match (x - from).rem_euclid(TURNS) { 0 => true, 2 => die(lift * 8 + i, 64 + x, LONG) > 0, _ => false };
                let (a, b) = ((t[0] - TURNS..=t[0]).rev().find(|x| ends(*x)).unwrap_or(t[0]), (t[0] + 1..=t[0] + TURNS).find(|x| ends(*x)).unwrap_or(t[0] + 1));
                if let Some(cut) = self.cut([a * TILE, v], [b * TILE, v + broad], t) { all.push(self.bed(cut, |whim| lay_out(SPRUNG, whim), BOARD, Stuff::Wood, Cut::Flat)); }
            }
            v += broad;
        }
        // One lies under every edge between two tiles, from wall to wall.
        let own = self.level(t);
        for k in [t[0], t[0] + 1] {
            let there = |y: i32| own.is_some() && self.level([k - 1, y]) == own && self.level([k, y]) == own;
            if !there(t[1]) { continue; }
            let (a, b) = ((0..).take_while(|n| there(t[1] - n)).last().unwrap_or(0), (0..).take_while(|n| there(t[1] + n)).last().unwrap_or(0));
            all.push(self.bed(([k * TILE - BEARER.0 / 2, (t[1] - a) * TILE], [k * TILE + BEARER.0 / 2, (t[1] + b + 1) * TILE]), |_| -BOARD * PART, BEARER.1, Stuff::Wood, Cut::Along(1)));
        }
        all
    }
    /// How feet go from each doorway to every other: the shortest way over the room's tiles round whatever was built there, pulled straight.
    /// What stood there once counts for good, for it is long that wears a floor. What anybody can carry off never did.
    fn walked(&self, m: &Room, doors: &[[i32; 2]]) -> Vec<Vec<[i32; 2]>> {
        if doors.len() < 2 { return vec![]; }
        let f = self.f;
        let (w, h) = (m.w as usize, m.h as usize);
        let mut free: Vec<bool> = (0..w * h).map(|k| { let i = ((m.y + (k / w) as i32) * f.w + m.x + (k % w) as i32) as usize; f.room_at[i] == m.id as i16 && f.tiles[i].open() }).collect();
        let at = |x: i32, y: i32| (x >= m.x && y >= m.y && x < m.x + m.w && y < m.y + m.h).then(|| ((y - m.y) * m.w + x - m.x) as usize);
        for t in f.things.iter().filter(|t| in_the_way(t.kind)) { if let Some(k) = at(t.x as i32, t.y as i32) { free[k] = false; } }
        let mid = |k: usize| [(m.x + (k % w) as i32) * TILE + TILE / 2, (m.y + (k / w) as i32) * TILE + TILE / 2];
        let clear = |a: [i32; 2], b: [i32; 2]| {
            let n = ((b[0] - a[0]).abs().larger((b[1] - a[1]).abs()) / 4).max(1);
            (0..=n).all(|s| [[-ROUND, -ROUND], [ROUND, -ROUND], [-ROUND, ROUND], [ROUND, ROUND]].iter().all(|o| at((a[0] + (b[0] - a[0]) * s / n + o[0]).div_euclid(TILE), (a[1] + (b[1] - a[1]) * s / n + o[1]).div_euclid(TILE)).is_some_and(|k| free[k])))
        };
        // Where one is on coming through a doorway.
        let inside: Vec<Option<usize>> = doors.iter().map(|d| (0..w * h).filter(|k| free[*k]).min_by_key(|k| { let c = mid(*k); ((c[0] - d[0]).pow(2) + (c[1] - d[1]).pow(2), *k) })).collect();
        let mut all = vec![];
        for a in 1..doors.len() {
            let Some(start) = inside[a] else { continue };
            let (mut far, mut from) = (vec![i32::MAX; w * h], vec![start; w * h]);
            let mut next = BinaryHeap::from([Reverse((0, start))]);
            far[start] = 0;
            while let Some(Reverse((d, k))) = next.pop() {
                if d > far[k] { continue; }
                let (x, y) = ((k % w) as i32, (k / w) as i32);
                let open = |x: i32, y: i32| x >= 0 && y >= 0 && x < m.w && y < m.h && free[(y * m.w + x) as usize];
                for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)] {
                    // Nobody goes through a corner.
                    if !open(x + dx, y + dy) || !open(x + dx, y) || !open(x, y + dy) { continue; }
                    let (n, d) = (((y + dy) * m.w + x + dx) as usize, d + if dx != 0 && dy != 0 { 7 } else { 5 });
                    if d < far[n] { (far[n], from[n]) = (d, k); next.push(Reverse((d, n))); }
                }
            }
            for b in 0..a {
                let Some(end) = inside[b].filter(|e| far[*e] < i32::MAX) else { continue };
                let (mut k, mut steps) = (end, vec![mid(end)]);
                while k != start { k = from[k]; steps.push(mid(k)); }
                let (mut way, mut i) = (vec![doors[b], steps[0]], 0);
                while i + 1 < steps.len() {
                    i = (i + 2..steps.len()).rev().find(|j| clear(steps[i], steps[*j])).unwrap_or(i + 1);
                    way.push(steps[i]);
                }
                way.push(doors[a]);
                all.push(way);
            }
        }
        all
    }
    /// The lines on which the roof is borne, about a tile, by where they cross that side of the plan: over the middle of every pillar, and else at every second
    /// edge between tiles that has none close by.
    fn lines(&self, side: usize, t: i32) -> Vec<i32> {
        let post = |k: i32| self.posts.iter().any(|p| p[side] == k);
        (t - 4..=t + 4).flat_map(|k| [(k.rem_euclid(2) == 0 && !post(k) && !post(k - 1)).then_some(k * TILE), post(k).then_some(k * TILE + TILE / 2)]).flatten().collect()
    }
    /// Whether something that bears lies on such a line over a tile, and if so how broad and deep it is. None along a wall, which bears the slabs itself,
    /// nor where the roof goes up or down.
    fn bears(&self, side: usize, at: i32, along: i32, own: i32) -> Option<(i32, i32)> {
        let tile = |x: i32| if side == 0 { [x, along] } else { [along, x] };
        let beam = at.rem_euclid(TILE) != 0 && self.beamed(tile(at.div_euclid(TILE)), 1 - side);
        if !beam && side == 1 && self.way != Way::Vault { return None; }
        let size = match (self.way, beam) { (Way::Joists, false) => JOIST, (Way::Joists, true) => BEAM, (_, false) => RIB, _ => GREAT };
        [at - size.0 / 2, at + size.0 / 2 - 1].iter().all(|x| self.level(tile(x.div_euclid(TILE))) == Some(own)).then_some(size)
    }
    /// Where the roof goes up beside a tile somebody had to bear that edge: a beam lies under it, from wall to wall, and what crosses it ends on it. Its middle
    /// line and which size it has, on either side of a tile that has one.
    fn kerbs(&self, side: usize, t: [i32; 2], own: i32) -> Vec<(i32, (i32, i32))> {
        let on = |k: i32, by: i32| { let mut q = t; (q[1 - side], q[side]) = (k, t[side] + by); self.level(q) };
        let up = |by: i32| {
            let all = |way: i32| (0..).map(move |n| t[1 - side] + way * n).take_while(|k| on(*k, 0) == Some(own)).any(|k| on(k, by).is_some_and(|l| l > own));
            all(1) || all(-1)
        };
        let (broad, deep) = if self.way == Way::Joists { BEAM } else { GREAT };
        [(-1, t[side] * TILE + broad / 2), (1, (t[side] + 1) * TILE - broad / 2)].into_iter().filter(|e| up(e.0)).map(|e| (e.1, (broad, deep - side as i32))).collect()
    }
    /// How deep the boss is where two such lines cross, if both are there.
    fn boss(&self, x: i32, y: i32, own: i32) -> Option<i32> {
        let mut deep = 0;
        for a in [x - BOSS / 2, x + BOSS / 2 - 1] { for b in [y - BOSS / 2, y + BOSS / 2 - 1] {
            deep = deep.larger(self.bears(0, x, b.div_euclid(TILE), own)?.1).larger(self.bears(1, y, a.div_euclid(TILE), own)?.1);
            self.level([a.div_euclid(TILE), b.div_euclid(TILE)]).filter(|l| *l == own)?;
        } }
        Some(deep + BOSS_DOWN)
    }
    /// Slabs go across from line to line. Under every line lies a joist or a rib, and under those the beams, from pillar to pillar and on into the wall.
    fn overhead(&self, t: [i32; 2]) -> Vec<Bed> {
        let Some(own) = self.level(t) else { return vec![] };
        let lift = t[1].div_euclid(2);
        let lines = [self.lines(0, t[0]), self.lines(1, t[1])];
        let yard_cap = self.f.is_country() && self.room == Some(crate::land::Spot::Yard as usize);
        let mut all = vec![];
        for l in lines[0].windows(2).filter(|l| l[1] > t[0] * TILE && l[0] < (t[0] + 1) * TILE) {
            let (wood, tiles) = (self.look == Biome::Timber, self.look == Biome::Cistern);
            let (all_rows, pitch) = if wood { (BOARDS, i32::MAX) } else if tiles { (&[TILES.rows][..], TILES.pitch) } else { (ROWS, i32::MAX) };
            let splits = all_rows[within(hash(lift, l[0], 1, self.salt ^ 0x52), all_rows.len() as i32) as usize];
            let mut v = lift * LIFT;
            for (k, broad) in splits.iter().enumerate() {
                let mut u = l[0];
                while v + broad > t[1] * TILE && v < (t[1] + 1) * TILE && u < l[1] {
                    let to = l[1].smaller(u.saturating_add(pitch));
                    if to > t[0] * TILE && u < (t[0] + 1) * TILE && let Some((from, to)) = self.cut([u, v], [to, v + broad], t) {
                        // Each cap course ends at the edge of its own tile. Beams continue below.
                        let cut = if yard_cap {
                            ([0, 1].map(|d| from[d].larger(t[d] * TILE)), [0, 1].map(|d| to[d].smaller((t[d] + 1) * TILE)))
                        } else { (from, to) };
                        let mut b = self.bed(cut, |whim| within(whim, SAGS + 1), if wood || tiles { BOARD } else { THICK.0 + within(hash(l[0], lift, k as i32, self.salt), THICK.1 - THICK.0 + 1) }, roofed(self.look).0, Cut::Flat);
                        if tiles { b.sort = Some(Sort::Tile); }
                        all.push(b);
                    }
                    u = to;
                }
                v += broad;
            }
        }
        for side in 0..2 {
          let kerbs = self.kerbs(side, t, own);
          for (at, kerb) in lines[side].iter().map(|l| (l, None)).chain(kerbs.iter().map(|k| (&k.0, Some(k.1)))) {
            let run = 1 - side;
            let Some((broad, deep)) = kerb.or_else(|| self.bears(side, *at, t[run], own)) else { continue };
            if t[side] < (at - broad / 2).div_euclid(TILE) || t[side] > (at + broad / 2 - 1).div_euclid(TILE) { continue; }
            let same = |k: i32| if kerb.is_some() { let mut q = t; q[run] = k; self.level(q) == Some(own) } else { self.bears(side, *at, k, own) == Some((broad, deep)) };
            let mut lay = |p: i32, q: i32| {
                let (mut a, mut b) = (t[run], t[run]);
                while a * TILE > p && same(a - 1) { a -= 1; }
                while (b + 1) * TILE < q && same(b + 1) { b += 1; }
                let (mut from, mut to) = ([at - broad / 2; 2], [at + broad / 2; 2]);
                (from[run], to[run]) = (p.larger(a * TILE), q.smaller((b + 1) * TILE));
                all.push(self.bed((from, to), |_| deep * 4, deep, if self.way == Way::Joists { Stuff::Wood } else { roofed(self.look).1 }, Cut::Along(run as u8)));
            };
            if self.way == Way::Joists { lay(i32::MIN / 2, i32::MAX / 2); continue; }
            // Of stone it is as many wedges as it takes from boss to boss.
            let cross: Vec<i32> = lines[run].iter().copied().filter(|c| kerb.is_none() && (if side == 0 { self.boss(*at, *c, own) } else { self.boss(*c, *at, own) }).is_some()).collect();
            let mut ends: Vec<i32> = cross.iter().flat_map(|c| [c - BOSS / 2, c + BOSS / 2]).collect();
            for k in (t[run] * TILE).div_euclid(WEDGE) - 3..=((t[run] + 1) * TILE).div_euclid(WEDGE) + 3 {
                let j = k * WEDGE + within(hash(k, *at, side as i32, self.salt ^ 0x53), 2 * WEDGE_STRAY + 1) - WEDGE_STRAY;
                if cross.iter().all(|c| (j - c).abs() >= BOSS / 2 + RIB.0) { ends.push(j); }
            }
            ends.sort_unstable();
            for e in ends.windows(2).filter(|e| e[1] > t[run] * TILE && e[0] < (t[run] + 1) * TILE && e[1] > e[0]) { if !cross.contains(&(e[0] + BOSS / 2)) { lay(e[0], e[1]); } }
          }
        }
        if self.way != Way::Joists { for x in &lines[0] { for y in &lines[1] {
            let ([a, b], half) = ([x, y], BOSS / 2);
            if (0..2).any(|k| [*a, *b][k] + half <= t[k] * TILE || [*a, *b][k] - half >= (t[k] + 1) * TILE) { continue; }
            if let Some(deep) = self.boss(*x, *y, own) { all.push(self.bed(([a - half, b - half], [a + half, b + half]), |_| deep * 4, deep, roofed(self.look).1, Cut::Boss)); }
        } } }
        all
    }
}

/// How far a grain is from a straight piece of way, squared.
fn off(a: [i32; 2], b: [i32; 2], u: i32, v: i32) -> i64 {
    let (d, p) = ([(b[0] - a[0]) as i64, (b[1] - a[1]) as i64], [(u - a[0]) as i64, (v - a[1]) as i64]);
    let long = (d[0] * d[0] + d[1] * d[1]).max(1);
    let t = (p[0] * d[0] + p[1] * d[1]).clamp(0, long);
    let q = [p[0] - d[0] * t / long, p[1] - d[1] * t / long];
    q[0] * q[0] + q[1] * q[1]
}

/// How many are thrown for a stone.
const DICE: usize = 15;
/// The rock of the quarry, `deep` grains down in it, looked up in what `bedded` says of all of it.
pub(crate) fn rock(deep: i32) -> i32 {
    static ALL: std::sync::OnceLock<Vec<i8>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| (0..QUARRY).map(|d| blocks::bedded(d, THIN.0, THIN.1, BEDS) as i8).collect())[deep.rem_euclid(QUARRY) as usize] as i32
}
/// How far up or down one lies, by how many of a thousand do.
fn lay_out(of: &[(i32, i32)], whim: u32) -> i32 { let r = within(whim, 1000); of.iter().find(|o| r < o.0).map_or(0, |o| o.1) }
/// A board splits along its grain, and most where feet go; and a short one that they went over may have been trodden through.
fn rots(whim: u32, worn: i32, long: i32) -> Still {
    let r = within(whim, 1000);
    if worn > 0 && long <= 2 * TILE && r < TRODDEN { Still::Gone } else if r < SPLIT.0 + worn * SPLIT.1 { Still::Cracked } else { Still::Whole }
}
/// A grain of a board: its rings, which stand up where feet have rubbed what is soft between them; the heads of its nails; and dirt in the gap beside it, as
/// wide as it has shrunk.
fn board(b: &Bed, one: &One, u: i32, v: i32) -> Grain {
    let k = b.along as usize;
    let (x, y) = ([u, v][k] - b.from[k], [u, v][1 - k] - b.from[1 - k]);
    let (long, broad) = (b.to[k] - b.from[k], b.to[1 - k] - b.from[1 - k]);
    let dirt = |high: i32| Grain { high: high as i8, tone: (within(hash(u, v, 0, 98), 3) - DAMP - 1) as i8, of: Some((b.id, Stuff::Earth)) };
    // Under one that nothing holds there is only the dark, and one sees into it at both its ends, and where it has snapped.
    let held = !matches!(b.still, Still::Loose | Still::Broken);
    let dark = Grain { tone: -DARK as i8, ..GAP };
    if b.still == Still::Gone { return dirt(-BOARD * PART - 2 - within(hash(u / 3, v / 3, 0, 99), 4)); }
    let Some((_, top)) = one.column(x, y) else { return if held { dirt(-JOINT) } else { dark } };
    if !held && x.smaller(long - 1 - x) < APART { return dark; }
    let Some(broke) = (if held { Some(0) } else { snapped(b, x, y, long) }) else { return dark };
    let die = |k: i32, n: i32| within(hash(b.id as i32, k, 0, 95), n);
    // It split from one end on, along the grain.
    if b.still == Still::Cracked {
        let from = if die(20, 2) == 0 { x } else { long - 1 - x };
        if from < long / 3 + die(21, long / 3 + 1) && y == broad / 2 + die(22, 3) - 1 + within(hash(b.id as i32, x / 7, 1, 94), 2) { return Grain { high: (b.up - SPLITS).larger(-LOW) as i8, tone: -DAMP as i8, of: Some((b.id, b.of)) }; }
    }
    // Two nails in each bearer it goes over, and two in the one it ends on. They went down with a bearer that is gone.
    let near = (x + TILE / 2).div_euclid(TILE) * TILE;
    let at = |k: i32| if near == 0 { NAIL } else if near == long { long - 1 - NAIL } else { near + within(hash(b.id as i32, near, k, 93), 3) - 1 };
    if held && (0..2).any(|k| x == at(k) && y == (1 + 2 * k) * broad / 4) { return Grain { high: (b.up + (b.worn == 0) as i32).clamp(-LOW, HIGH) as i8, tone: b.worn as i8, of: Some((b.id, Stuff::Iron)) }; }
    let at = [x, y, (top - 1).div_euclid(PART)];
    let (ring, soft) = (one.tone(at), (b.worn > 0 && !one.hard(at)) as i32);
    Grain { high: (b.up + top - one.size[2] - soft - broke).clamp(-LOW, HIGH) as i8, tone: if held { ring + b.worn * RUBBED } else { ring.smaller(0) - SEEPS } as i8, of: Some((b.id, b.of)) }
}
/// A grain of a face. How high it is comes of what was done to the stone: a joint all round, a rim worn round, corners off, a face
/// dressed a little out of true with the strokes of the chisel in it, until feet have rubbed them off, and pits where the rock is soft.
/// `dice`: what was thrown for the whole stone, once for all its grains.
fn seen(lay: &Lay, b: &Bed, one: Option<&One>, dice: &[u32; DICE], u: i32, v: i32) -> Grain {
    if let Some(o) = one { return if b.sort == Some(Sort::Board) { board(b, o, u, v) } else { crate::courses::small(lay.look, b, o, u, v) }; }
    if b.of == Stuff::Iron && b.cut == Cut::Flat { return if lay.roof && !crate::courses::vent(b) { crate::courses::plate(b, u, v) } else { crate::courses::grate(lay.look, b, u, v) }; }
    let of = Some((b.id, b.of));
    if b.beam && b.of == Stuff::Wood { return Grain { high: b.up as i8, tone: 0, of }; }
    let die = |k: i32, n: i32| within(dice[k as usize], n);
    match b.cut {
        Cut::Flat => {}
        // A moulding on both edges, and a joint where the next wedge begins.
        Cut::Along(k) => {
            let (k, p) = (k as usize, [u, v]);
            if p[k] == b.from[k] { return Grain { high: (b.up - JOINT - MOULD[0]).max(1) as i8, tone: 0, of: None }; }
            let edge = (p[1 - k] - b.from[1 - k]).smaller(b.to[1 - k] - 1 - p[1 - k]) as usize;
            return Grain { high: (b.up - MOULD.get(edge).unwrap_or(&0)) as i8, tone: rock(die(7, QUARRY)) as i8, of };
        }
        // Turned: a knob, a groove round it, and a rounded rim. In halves of a grain from the middle, squared.
        Cut::Boss => {
            let r = (2 * u + 1 - b.from[0] - b.to[0]).pow(2) + (2 * v + 1 - b.from[1] - b.to[1]).pow(2);
            let half = b.to[0] - b.from[0];
            if r > half * half { return NOTHING; }
            return Grain { high: (b.up - TURNED.iter().find(|t| r <= t.0 * t.0).map_or(TURNED_RIM, |t| t.1)) as i8, tone: rock(die(7, QUARRY)) as i8, of };
        }
    }
    let (wide, deep) = (b.to[0] - b.from[0], b.to[1] - b.from[1]);
    let (l, r, n, s) = (u - b.from[0], b.to[0] - 1 - u, v - b.from[1], b.to[1] - 1 - v);
    // The joint is the near edge's, so that two stones have one grain between them.
    let edge = (l - 1).smaller(r).smaller(n - 1).smaller(s);
    let off = die((l > r) as i32 + 2 * (n > s) as i32, CORNER + 1).smaller(wide.smaller(deep) / 4);
    let corner = (l - 1).smaller(r) + (n - 1).smaller(s) - off;
    // What has come up into the gap is the ground it lay on.
    let earth = |high: i32| Grain { high: high as i8, tone: (within(hash(u / 2, v / 2, 0, 98), 3) + within(hash(u, v, 0, 98), 3) - DAMP) as i8, of: Some((b.id, Stuff::Earth)) };
    // Under the sky earth washes into every joint, and where nobody treads there is moss on it.
    if b.open && b.still != Still::Gone && (edge < 0 || corner < 0) {
        let moss = b.worn == 0 && within(hash(u.div_euclid(5), v.div_euclid(5), 1, 98), 100) + within(hash(u, v, 1, 98), 30) < MOSSY;
        let g = earth(FILLED - within(hash(u / 2, v / 2, 2, 98), 2));
        return if moss { Grain { high: g.high + 1, tone: g.tone + 2, of: Some((b.id, Stuff::Creeper)) } } else { g };
    }
    if b.still == Still::Gone { return earth(EARTH.0 + within(hash(u / 3, v / 3, 0, 99), 3)); }
    let held = !matches!(b.still, Still::Loose | Still::Broken);
    // Under one that is held by nothing there is only the dark, and one sees into it all round and through the crack.
    let gap = if held { GAP } else { Grain { tone: -DARK as i8, ..GAP } };
    if edge.smaller(corner) < if held { 0 } else { APART } { return gap; }
    let Some(broke) = (if held { Some(0) } else { broken(b, u, v) }) else { return gap };
    // It broke across its shorter side, near the middle, for there it is weakest; and one half has sunk.
    let (along, across, long) = if wide > deep { (l, n, wide) } else { (n, l, deep) };
    let from = if b.still == Still::Cracked { along - long / 2 - (die(12, 9) - 4) * (across - wide.smaller(deep) / 2) / 12 - within(hash(b.id as i32, across / 3, 0, 94), 3) } else { i32::MAX };
    if from == 0 { return earth(EARTH.1); }
    let sunk = if from != i32::MAX && (from > 0) == (die(13, 2) == 0) { 1 + die(14, 2) } else { 0 };
    let rim = edge.smaller(corner).smaller(from.saturating_abs() - 1);
    let round = (2 - rim).max(0) + (b.worn > 0 && rim < 3) as i32;
    let tilt = ((die(5, 5) - 2) * (l - r) / wide + (die(6, 5) - 2) * (n - s) / deep) / 2;
    // It was split along a bed of the rock, and nearly true to it: over the face one comes down a bed or two.
    let down = die(7, QUARRY) + ((die(8, 2 * DIPS + 1) - DIPS) * l + (die(9, 2 * DIPS + 1) - DIPS) * n) / 16;
    let tone = rock(down);
    if b.open {
        // Rain and feet have had the chisel's strokes off long ago and made one face of it, light or dark as its bed was. What is left are
        // chips at the edge, and a pit here and there where it is soft.
        let own = rock(die(7, QUARRY));
        let bit = |size: i32, k: i32| within(hash(u.div_euclid(size), v.div_euclid(size), k, 97), 100);
        let chip = if rim < 3 && bit(3, 1) < CHIPPED { 2 } else { 0 };
        let pit = (bit(2, 2) < PITTED - own) as i32;
        return Grain { high: (b.up + tilt - (1 - rim).max(0) - sunk - chip - pit).clamp(-LOW, HIGH) as i8, tone: (own * 2 / 3 + (tone - own).signum() + b.worn * RUBBED + BLEACHED - pit) as i8, of };
    }
    // The mason went over it in rows, one way, and set the chisel anew after every stroke.
    let (row, on) = if die(10, 2) == 0 { (l + n / 3, n) } else { (n + l / 3, l) };
    let stroke = row.rem_euclid(STROKES) == 0 && within(hash(b.id as i32, row.div_euclid(STROKES), (on + die(11, 64)) / STROKE, 96), 100) >= LIFTED;
    let dressed = stroke && b.worn == 0 && edge > 0;
    let pit = tone < 0 && within(hash(u / 2, v / 2, 0, 97), 100) < -tone * PITS;
    Grain { high: (b.up + tilt - round - sunk - broke - dressed as i32 - pit as i32).clamp(-LOW, HIGH) as i8, tone: if held { tone + b.worn * RUBBED - (b.worn == 0) as i32 } else { tone.min(0) - SEEPS } as i8, of }
}

/// A board that nothing holds has snapped across, with splinters where it did: once, and twice when it is in pieces. How far the piece has sunk that a grain is
/// in; None in the crack.
fn snapped(b: &Bed, x: i32, y: i32, long: i32) -> Option<i32> {
    let n = if b.still == Still::Broken { 2 } else { 1 };
    let at = |k: i32| long * (k + 1) / (n + 1) + within(hash(b.id as i32, k, 0, 91), 7) - 3 + within(hash(b.id as i32, y, k, 92), 4) - 1;
    if (0..n).any(|k| x == at(k) || x == at(k) + 1) { return None; }
    let piece = (0..n).filter(|k| x > at(*k)).count() as i32;
    Some(if n == 1 { 0 } else { within(hash(b.id as i32, piece, 0, 90), DROPS + 1) })
}
/// Cracks run from a place near its middle out to its edges, crooked: all of them once it is in pieces, and before that one right across.
/// How far the piece has sunk that a grain is in; None in a crack.
fn broken(b: &Bed, u: i32, v: i32) -> Option<i32> {
    let die = |k: i32, n: i32| within(hash(b.id as i32, k, 0, 91), n);
    let long = [0, 1].map(|k| b.to[k] - b.from[k]);
    let mid = [0, 1].map(|k| b.from[k] + long[k] / 2 + die(k as i32, long[k] / 3 + 1) - long[k] / 6);
    let stray = |on: i32, k: i32| within(hash(b.id as i32, on.div_euclid(3), k, 92), 3) - 1;
    let p = [u + stray(v, 0), v + stray(u, 1)];
    // One to each side, and which of them began.
    let ends = [0, 1, 2, 3].map(|s: usize| { let (k, mut e) = (s % 2, [0; 2]); (e[k], e[1 - k]) = (if s < 2 { b.from[k] } else { b.to[k] }, b.from[1 - k] + long[1 - k] / 6 + die(4 + s as i32, long[1 - k] * 2 / 3)); e });
    let first = die(8, 4) as usize;
    if b.still == Still::Loose { return [first, (first + 2) % 4].iter().all(|s| off(mid, ends[*s], p[0], p[1]) >= CRACK).then_some(0); }
    // Not every one of them has four.
    let there = |s: &usize| *s != (first + 1) % 4 || die(9, 2) == 0;
    if (0..4).filter(there).any(|s| off(mid, ends[s], p[0], p[1]) < CRACK) { return None; }
    let side = (0..4).filter(there).fold(0, |all, s| all << 1 | ((ends[s][0] - mid[0]) * (v - mid[1]) > (ends[s][1] - mid[1]) * (u - mid[0])) as i32);
    Some(within(hash(b.id as i32, side, 0, 90), DROPS + 1))
}

impl Floor {
    /// Exposed flagstone in the courtyard, away from things that stand on it.
    pub(crate) fn yard_paving(&self, tile: usize) -> bool {
        self.yard_surface(tile)
            && self.soil[tile] == crate::land::Soil::Built
            && self.flags[tile] & crate::map::SOLID == 0
            && self.door_at[tile] < 0
            && self.steps_in(tile).is_none()
            && self.deck_over(tile).is_none()
            && self.lining_at(tile).is_none()
            && !self.floor_hole(tile)
            && !self.things.iter().any(|t| !t.gone && self.idx(t.x, t.y) == tile)
    }

    /// Damaged tiles and faces, with their columns in grain coordinates and depths in grains.
    pub fn paving_cuts(&self) -> impl Iterator<Item = (usize, bool, &[[i32; 3]])> { self.walls.paving_cuts() }

    /// Columns cut from above. Height counts grains from the laid ceiling.
    pub fn roof_top_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> { self.walls.roof_top_cuts() }

    /// Individual holes in the laid roof, including grains between its top and underside.
    pub fn roof_grain_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> { self.walls.roof_grain_cuts() }

    /// Missing support grains. Mask bit zero is the first grain below the original roof.
    pub fn support_cuts(&self) -> impl Iterator<Item = (usize, &[[i32; 3]])> { self.walls.support_cuts() }

    pub(crate) fn roof_top_limit(cuts: &[[i32; 3]], u: i32, v: i32) -> i32 {
        cuts.binary_search_by_key(&(u, v), |&[x, y, _]| (x, y)).map_or(i32::MAX, |i| cuts[i][2])
    }

    pub(crate) fn paving_depth(cuts: &[[i32; 3]], u: i32, v: i32) -> i32 {
        cuts.binary_search_by_key(&(u, v), |&[x, y, _]| (x, y)).map_or(0, |i| cuts[i][2])
    }

    pub(crate) fn paving_recess(&self, tile: usize, x: f32, y: f32, roof: bool) -> f32 {
        let cuts = self.walls.paving_cut(tile, roof);
        let pierced = if roof { self.walls.roof_grain_cut(tile) } else { &[] };
        Self::recess(cuts, pierced, x, y)
    }
    /// The same for whoever has the cuts of that tile to hand.
    pub(crate) fn recess(cuts: &[[i32; 3]], pierced: &[[i32; 3]], x: f32, y: f32) -> f32 {
        if cuts.is_empty() && pierced.is_empty() { return 0.; }
        let (u, v) = ((x * TILE as f32).floor() as i32, (y * TILE as f32).floor() as i32);
        let mut depth = Self::paving_depth(cuts, u, v);
        while pierced.binary_search(&[u, v, depth]).is_ok() { depth += 1; }
        depth as f32 * gem_matter::GRAIN
    }

    /// How a room is roofed. Fine masons worked where it was to be looked at, and the deeper, the more of them; a flat vault leans on its walls, and
    /// only as far as it reaches from one to the other.
    pub fn roof_way(&self, room: usize) -> Way {
        let m = &self.rooms[room];
        if self.is_country() && room == crate::land::Spot::GardenGate as usize { return Way::Ribs; }
        // Carpenters have beams.
        if m.biome == Biome::Timber { return Way::Joists; }
        let fine = match (m.kind, self.site(room).purpose) {
            (RoomKind::Exit | RoomKind::Shrine | RoomKind::Boss | RoomKind::Memory | RoomKind::Ledger, _) | (_, Purpose::Throne | Purpose::Chapel | Purpose::Shrine | Purpose::Library) => 2,
            (RoomKind::Treasure | RoomKind::Shop | RoomKind::Vault, _) | (_, Purpose::Armoury | Purpose::Archive | Purpose::Refectory | Purpose::Market) => 1,
            _ => 0,
        } + (self.depth >= DEEP) as i32;
        match fine.larger(no_wood(m.biome) as i32) { 0 => Way::Joists, 1 => Way::Ribs, _ if m.w.smaller(m.h) > REACHES => Way::Ribs, _ => Way::Vault }
    }
    /// Whether a passage goes down the plan at a tile rather than across it, by where it is longer. None where there is no passage.
    pub fn goes_down(&self, x: i32, y: i32) -> Option<bool> {
        let way = |x: i32, y: i32| x >= 0 && y >= 0 && x < self.w && y < self.h && { let i = (y * self.w + x) as usize; self.room_at[i] < 0 && self.door_at[i] < 0 && self.tiles[i].open() };
        if !way(x, y) { return None; }
        let long = |dx: i32, dy: i32| (1..LOOKS).take_while(|k| way(x + dx * k, y + dy * k)).count();
        Some(long(0, 1) + long(0, -1) > long(1, 0) + long(-1, 0))
    }
    /// The same with whose way of building it is there. Only what goes one way and was built in one is one passage.
    pub fn passage(&self, x: i32, y: i32) -> Option<(bool, Biome)> { self.goes_down(x, y).map(|d| (d, self.near_at((y * self.w + x) as usize))) }
    /// The floor or the roof of the room a tile is in, for whoever wants more than one tile of it; or of the passage, and then it knows only those tiles
    /// where that goes the same way. None where nobody laid any: caves, water and doorways.
    pub fn laid(&self, x: i32, y: i32, roof: bool) -> Option<Lay<'_>> { Lay::of(self, x, y, roof, false) }
    pub(crate) fn laid_bearers(&self, x: i32, y: i32) -> Option<Lay<'_>> { Lay::of(self, x, y, true, true) }
    /// The flags that reach over a tile, each whole.
    pub fn flags(&self, x: i32, y: i32) -> Vec<Bed> { self.laid(x, y, false).map_or(vec![], |l| l.beds(x, y)) }
    /// What was laid at the point where a blow meets the floor.
    pub(crate) fn flag_under(&self, x: f32, y: f32) -> Option<Stuff> {
        self.paving_stuff(x, y, false)
    }
    /// What was laid above or below a point, beyond the beams.
    pub(crate) fn paving_stuff(&self, x: f32, y: f32, roof: bool) -> Option<Stuff> {
        let (u, v) = ((x * TILE as f32).floor() as i32, (y * TILE as f32).floor() as i32);
        let (i, j) = (u.div_euclid(TILE), v.div_euclid(TILE));
        if roof && self.inside(i, j) && self.roof_bare((j * self.w + i) as usize) { return None; }
        let bed = self.laid(i, j, roof)?.beds(i, j).into_iter()
            .find(|b| !b.beam && b.still != Still::Gone && b.holds(u, v))?;
        let tile = (j * self.w + i) as usize;
        let through = !roof && self.yard_surface(tile)
            && Self::paving_depth(self.walls.paving_cut(tile, false), u, v) >= bed.thick;
        (!through).then_some(bed.of)
    }

    /// The backing already touches the air at this coordinate, while adjoining flags still stand.
    pub(crate) fn yard_cut_through(&self, x: f32, y: f32, tile: usize) -> bool {
        self.yard_surface(tile) && self.paving_recess(tile, x, y, false) >= THICK.0 as f32 * gem_matter::GRAIN
            && self.flag_under(x, y).is_none()
    }
    pub(crate) fn yard_cut_material(&self, x: f32, y: f32, tile: usize) -> Option<Stuff> {
        self.yard_cut_through(x, y, tile).then(|| self.yard_material(x, y, self.bare_at(x, y) - gem_matter::GRAIN / 2.))
    }

    /// A plate can span across either axis. The weakest cross-section limits each span.
    fn cap_section(&self, x: i32, y: i32) -> u32 {
        const SIDE: usize = TILE as usize;
        let Some(grains) = self.roof_grains(x, y) else { return 0 };
        let mut thickness = [0u32; SIDE * SIDE];
        for layer in grains.chunks_exact(thickness.len()) {
            for (thick, held) in thickness.iter_mut().zip(layer) { *thick += held.is_some() as u32; }
        }
        let mut widths = [[0u32; SIDE]; 2];
        for (i, high) in thickness.into_iter().enumerate() {
            // At a given width and material, bending capacity scales with thickness squared.
            let section = high * high;
            widths[0][i % SIDE] += section;
            widths[1][i / SIDE] += section;
        }
        widths.map(|axis| axis.into_iter().min().unwrap_or_default()).into_iter().max().unwrap_or_default()
    }

    /// The slabs and whatever bears them over a tile, each whole.
    pub fn overhead(&self, x: i32, y: i32) -> Vec<Bed> { self.laid(x, y, true).map_or(vec![], |l| l.beds(x, y)) }
    /// What one sees of a tile's floor, grain by grain, row by row; empty where it was not laid.
    pub fn flags_seen(&self, x: i32, y: i32) -> Vec<Grain> { self.laid(x, y, false).map_or(vec![], |l| l.seen(x, y)) }
    /// And of the roof over it, from below: there a higher number is nearer to the eye too.
    pub fn overhead_seen(&self, x: i32, y: i32) -> Vec<Grain> { self.laid(x, y, true).map_or(vec![], |l| l.seen(x, y)) }
}

impl crate::World {
    /// A shot takes the grain it encountered, including on the side of a slab.
    pub(crate) fn roof_shot(&mut self, hit: crate::pieces::RoofHit, way: gem_matter::V, damage: i32) {
        if hit.bore.is_some() { self.shoot_bore_roof(hit, way, damage); }
        else { self.chip_roof_shot(hit, way, damage); }
    }

    pub(crate) fn chip_roof_shot(&mut self, hit: crate::pieces::RoofHit, way: gem_matter::V, damage: i32) -> bool {
        use crate::ether::{Grain, Mind};
        use gem_matter::GRAIN;
        if damage <= 0 || self.floor.courtyard_ward_tile(hit.tile) { return false; }
        let [u, v, h] = hit.grain;
        let [x, y, z] = [(u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN,
            self.floor.roof_was(hit.tile) + (h as f32 + 0.5) * GRAIN];
        if h < 0 {
            return self.beam_worn_at([x, y, z], damage as f32 * GRAIN);
        }
        let settles = crate::crumbs::settles_as(hit.of).is_some();
        if !settles && !gem_matter::bank::fibrous(hit.of) || self.splinter_room() == 0 { return false; }
        if self.floor.walls.roof_grain_cut(hit.tile).binary_search(&hit.grain).is_ok() { return false; }
        let tile = (hit.tile as i32 % self.floor.w, hit.tile as i32 / self.floor.w);
        let before = self.floor.cap_section(tile.0, tile.1);
        if !self.floor.walls.roof_grain_remove(hit.tile, hit.grain) { return false; }
        let (u, v) = self.home(x, y, z - self.floor.ground_at(x, y), self.within(x, y));
        let launch = z - self.floor.ground_at(u, v);
        let chip = Grain::chip((u, v, launch.larger(GRAIN * 0.5)), Mind::Fly, (way.0, way.1, way.2),
            hit.of, hit.of.rgb().unwrap_or([112, 99, 83]));
        self.free(if settles { chip.rubble() } else { chip.splinter() });
        self.cap_weakened(hit.tile, before, self.floor.cap_section(tile.0, tile.1));
        self.sim.dirty = true;
        true
    }

    /// A hand drives into the material where it lands. A stronger blow reaches more columns, with its deepest cut at the middle.
    pub(crate) fn paving_hewn(&mut self, x: f32, y: f32, roof: bool, of: Stuff, power: f32, way: f32) -> bool {
        if power <= 0. { return false; }
        let [u, v] = [x, y].map(|p| (p * TILE as f32).floor() as i32);
        let radius = (3. + power.sqrt() * 7.).clamp(3., 11.) as i32;
        let salt = self.seed ^ self.time.to_bits();
        let (cx, cy) = (u.div_euclid(TILE), v.div_euclid(TILE));
        let yard = !roof && self.floor.yard_paving(self.floor.idx(x, y));
        let mut removed = 0;
        let mut splinters = self.splinter_room();
        for ty in (v - radius).div_euclid(TILE)..=(v + radius).div_euclid(TILE) {
            for tx in (u - radius).div_euclid(TILE)..=(u + radius).div_euclid(TILE) {
                if !self.floor.inside(tx, ty) { continue; }
                let tile = (ty * self.floor.w + tx) as usize;
                let from = self.player.z + crate::tuning::EYE_H - 0.1;
                let surface = if roof { self.floor.ceil[tile] } else { self.floor.ground[tile] };
                if self.floor.deck_shields(tile, from, surface) || yard && !self.floor.yard_paving(tile) { continue; }
                if tx != cx && ty != cy && !self.floor.tile(tx as f32 + 0.5, cy as f32 + 0.5).open()
                    && !self.floor.tile(cx as f32 + 0.5, ty as f32 + 0.5).open() { continue; }
                let work = |a: i32, b: i32, stuff| {
                    if stuff != of { return 0; }
                    let d = (a - u).pow(2) + (b - v).pow(2);
                    let rim = radius * radius + within(hash(a, b, salt as i32, 111), 5) - 2;
                    if d > rim { 0 } else if d * 9 <= rim && power >= 0.54 { 3 } else if d * 4 <= rim && power >= 0.24 { 2 } else { 1 }
                };
                removed += self.cut_paving((tx, ty), roof, work, &mut splinters)[of as usize];
            }
        }
        if removed == 0 { return false; }
        self.paving_spoil(x, y, roof, of, removed, way);
        true
    }

    /// Cut an exposed roof from the top, taking the highest surviving grain first.
    pub(crate) fn cut_roof_top(&mut self, (x, y): (i32, i32), work: impl Fn(f32, f32, f32, Stuff) -> i32, way: f32) -> bool {
        use gem_matter::GRAIN;
        let tile = (y * self.floor.w + x) as usize;
        let Some((low, grains)) = self.floor.laid_roof_grains(x, y, true).filter(|(_, g)| !g.is_empty()) else { return false; };
        let mut cuts = self.floor.walls.roof_top_cut(tile).to_vec();
        let mut removed = [0; Stuff::ALL.len()];
        let mut splinters = self.splinter_room();
        let (a, b) = (x * TILE, y * TILE);
        let height = self.floor.ceil[tile];
        let high = low + grains.len() as i32 / (TILE * TILE);
        let mut notched = false;
        for u in 0..TILE { for v in 0..TILE {
            let at = |z| grains[(((z - low) * TILE + v) * TILE + u) as usize];
            let Some(top) = (low..high).rev().find(|&z| at(z).is_some()) else { continue; };
            let of = at(top).unwrap();
            let (px, py) = ((a + u) as f32 * GRAIN + GRAIN * 0.5, (b + v) as f32 * GRAIN + GRAIN * 0.5);
            let mut left = work(px, py, height + (top + 1) as f32 * GRAIN, of);
            let mut z = top + 1;
            while left > 0 && z > low && at(z - 1) == Some(of) {
                if of.bears().breaks == gem_matter::breaks::Breaks::Rings { break; }
                if crate::crumbs::settles_as(of).is_none() {
                    if !gem_matter::bank::fibrous(of) || splinters == 0 { break; }
                    splinters -= 1;
                }
                z -= 1;
                left -= 1;
                removed[of as usize] += 1;
            }
            if z > top { continue; }
            notched |= z < 0;
            let (u, v) = (a + u, b + v);
            match cuts.binary_search_by_key(&(u, v), |&[a, b, _]| (a, b)) {
                Ok(i) => cuts[i][2] = z,
                Err(i) => cuts.insert(i, [u, v, z]),
            }
        } }
        if removed.iter().all(|&n| n == 0) { return false; }
        let before = self.floor.cap_section(x, y);
        self.floor.walls.roof_top_keeps(tile, cuts);
        self.cap_weakened(tile, before, self.floor.cap_section(x, y));
        self.sim.dirty = true;
        for (of, count) in Stuff::ALL.into_iter().zip(removed).filter(|(_, n)| *n > 0) {
            self.paving_spoil(x as f32 + 0.5, y as f32 + 0.5, true, of, count, way);
        }
        if notched { self.beams_notched(tile); }
        true
    }

    pub(crate) fn splinter_room(&self) -> i32 { (crate::tuning::ether::GRAINS_MAX / 2).saturating_sub(self.grains.len()) as i32 }

    /// Removes grains from a laid surface. The caller checks whether the strike can reach it.
    pub(crate) fn cut_paving(&mut self, (x, y): (i32, i32), roof: bool, work: impl Fn(i32, i32, Stuff) -> i32, splinters: &mut i32) -> [i32; Stuff::ALL.len()] {
        let mut removed = [0; Stuff::ALL.len()];
        let f = &self.floor;
        if !f.inside(x, y) { return removed; }
        let i = (y * f.w + x) as usize;
        if f.courtyard_ward_tile(i) { return removed; }
        let yard = !roof && f.yard_paving(i);
        let loose = !roof && f.heaps.on(i);
        if f.steps_in(i).is_some() || f.lining_at(i).is_some()
            || (loose && !yard) || (roof && f.ceil[i] != f.roof_was(i)) { return removed; }
        let Some(lay) = f.laid(x, y, roof) else { return removed };
        let beds = lay.beds(x, y);
        let visible = page(&lay, &beds, x, y, &|_| 0);
        if visible.is_empty() { return removed; }
        let mut cuts = f.walls.paving_cut(i, roof).to_vec();
        let pierced = if roof { f.walls.roof_grain_cut(i) } else { &[] };
        let worn = !cuts.is_empty();
        for u in 0..TILE { for v in 0..TILE {
            let Some((id, _)) = visible[(v * TILE + u) as usize].of else { continue };
            let (a, b) = (x * TILE + u, y * TILE + v);
            if loose && f.heaps.over(i, (u as f32 + 0.5) / TILE as f32, (v as f32 + 0.5) / TILE as f32) > 0.001 { continue; }
            // The bed supplies the grain that comes off, including at a mark on its surface.
            let Some(bed) = beds.iter().find(|k| k.id == id && k.still != Still::Gone && !k.beam && k.cut == Cut::Flat && k.holds(a, b)) else { continue };
            let of = bed.of;
            let cut = work(a, b, of);
            if cut <= 0 { continue; }
            let settles = crate::crumbs::settles_as(of).is_some();
            let cut = if settles { cut } else if gem_matter::bank::fibrous(of) { cut.smaller(*splinters) } else { 0 };
            if cut == 0 { continue; }
            let thick = if roof && f.cap_shaped(i) { f.cap_height(i, a, b).smaller(bed.thick) } else { bed.thick };
            let top = if roof { Floor::roof_top_limit(f.walls.roof_top_cut(i), a, b).smaller(thick) } else { thick };
            let most = if yard { top } else { CHIP_DEPTH.smaller(top - 1) };
            if most <= 0 { continue; }
            let entry = cuts.binary_search_by_key(&(a, b), |&[x, y, _]| (x, y));
            let old = entry.map_or(0, |j| cuts[j][2]);
            let (mut depth, mut taken) = (old, 0);
            while depth < most && taken < cut {
                if pierced.binary_search(&[a, b, depth]).is_err() { taken += 1; }
                depth += 1;
            }
            if taken == 0 { continue; }
            match entry {
                Ok(j) => cuts[j][2] = depth,
                Err(j) => cuts.insert(j, [a, b, depth]),
            }
            if !settles { *splinters -= taken; }
            removed[of as usize] += taken;
        } }
        if removed.iter().any(|&n| n > 0) {
            let broken = if yard && worn {
                failed_yard_flags((x, y), &beds, &visible, &cuts)
            } else { None };
            if let Some((total, left)) = broken {
                // A tile's backing is levelled by clearing the broken flags. The drop is the
                // volume cleared over this one square tile, including earlier cuts into the backing.
                let top = self.floor.bed(i);
                self.floor.walls.paving_forget(i, false);
                self.floor.sink(i, total as f32 * gem_matter::GRAIN.raised(3));
                self.floor.soil[i] = crate::land::Soil::Path;
                self.surface_lowered((x, y), top, self.floor.bed(i));
                self.sim.dirty = true;
                for (n, spare) in removed.iter_mut().zip(left) { *n += spare; }
            } else {
                let before = if roof { self.floor.cap_section(x, y) } else { 0 };
                self.floor.walls.paving_keeps(i, roof, cuts);
                if before > 0 { self.cap_weakened(i, before, self.floor.cap_section(x, y)); }
            }
            if !roof { self.flow_wake_paving(x, y); }
        }
        removed
    }

    /// Cut exposed backing wherever the point reaches through the laid surface.
    pub(crate) fn yard_backing_hewn(&mut self, x: f32, y: f32, by: f32) -> bool {
        use gem_matter::GRAIN;
        if by <= 0. { return false; }
        let tile = self.floor.idx(x, y);
        let [u, v] = [x, y].map(|p| (p * TILE as f32).floor() as i32);
        let radius = (2. + by.sqrt() * 12.).clamp(2., 7.) as i32;
        let depth = (by / GRAIN).ceil().clamp(1., BACKING_CUT as f32) as i32;
        let wide = radius * radius;
        let removed = self.cut_yard_backing(tile, Default::default(), |a, b, _, _| {
            let distance = (a - u).pow(2) + (b - v).pow(2);
            if distance > wide { 0 } else { 1 + (depth - 1) * (wide - distance) / wide }
        });
        for (of, n) in Stuff::ALL.into_iter().zip(removed).filter(|(_, n)| *n > 0) {
            self.paving_spoil(x, y, false, of, n, self.player.face);
        }
        removed.iter().any(|&n| n > 0)
    }

    /// Widen or deepen only the paths where grains of flagstone have already come out.
    pub(crate) fn cut_yard_backing(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>,
        work: impl Fn(i32, i32, f32, Stuff) -> i32) -> [i32; Stuff::ALL.len()] {
        use gem_matter::GRAIN;
        let mut removed = [0; Stuff::ALL.len()];
        if !self.floor.yard_paving(tile) || self.floor.walls.paving_cut(tile, false).is_empty() { return removed; }
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let top = self.floor.ground[tile];
        let laid = self.floor.flags(tx, ty);
        let mut cuts = self.floor.walls.paving_cut(tile, false).to_vec();
        let mut sill = None;
        for [a, b, d] in &mut cuts {
            let Some(flag) = laid.iter().find(|f| f.cut == Cut::Flat && !f.beam && f.still != Still::Gone && f.holds(*a, *b)) else { continue };
            if *d < flag.thick || *d >= flag.thick + BACKING_CUT { continue; }
            let [x, y] = [*a, *b].map(|c| (c as f32 + 0.5) * GRAIN);
            if self.floor.heaps.over(tile, x - tx as f32, y - ty as f32) > 0.001 { continue; }
            let surface = top - *d as f32 * GRAIN;
            let of = self.floor.yard_material(x, y, surface - GRAIN * 0.5);
            let depth = work(*a, *b, surface, of);
            if depth <= 0 { continue; }
            let limit = *sill.get_or_insert_with(|| self.surface_sill(tile, nearby).map_or(YARD_CUT_DEPTH, |z| ((top - z) / GRAIN).floor() as i32));
            let into = (*d + depth).smaller(flag.thick + BACKING_CUT).smaller(limit);
            while *d < into {
                let of = self.floor.yard_material(x, y, top - (*d as f32 + 0.5) * GRAIN);
                if of.bears().breaks == gem_matter::breaks::Breaks::Rings || crate::crumbs::settles_as(of).is_none() { break; }
                removed[of as usize] += 1;
                *d += 1;
            }
        }
        if removed.iter().any(|&n| n > 0) {
            self.floor.walls.paving_keeps(tile, false, cuts);
            self.flow_wake_paving(tx, ty);
            self.sim.dirty = true;
        }
        removed
    }

    pub(crate) fn paving_spoil(&mut self, x: f32, y: f32, roof: bool, of: Stuff, removed: i32, way: f32) {
        let settles = crate::crumbs::settles_as(of).is_some();
        let i = self.floor.idx(x, y);
        let high = if roof { self.floor.ceil_at(x, y) - self.floor.ground[i] - 0.06 } else { 0.06 };
        let salt = self.seed ^ self.time.to_bits();
        let rgb = of.rgb().unwrap_or([112, 99, 83]);
        if settles {
            // It is flung clear of the pocket; loose material otherwise shields the next cut.
            let (s, c) = way.sine_cosine();
            let mid = |i: usize| ((i as i32 % self.floor.w) as f32 + 0.5, (i as i32 / self.floor.w) as f32 + 0.5);
            let ahead = |i| { let (a, b) = mid(i); (a - x) * c + (b - y) * s };
            let there = self.floor.beside(i).filter(|&j| self.floor.tiles[j] == Tile::Floor && self.floor.flags[j] & crate::map::SOLID == 0 && self.floor.door_at[j] < 0)
                .max_by(|&a, &b| ahead(a).against(&ahead(b))).map_or((x, y), mid);
            self.wall_yields((of, rgb), removed as f32 * gem_matter::GRAIN.raised(3), (there.0, there.1, high), way, 1.4);
        } else {
            let mut rng = crate::rng::Rng::named(salt ^ i as u32, "paving splinters");
            for _ in 0..removed {
                let angle = way + rng.between(-1., 1.);
                let speed = rng.between(0.7, 1.7);
                let v = (angle.cosine() * speed, angle.sine() * speed, rng.between(0.3, 1.));
                self.free(crate::ether::Grain::chip((x, y, high), crate::ether::Mind::Fly, v, of, rgb).splinter());
            }
        }
    }
}

#[cfg(test)]
mod roof_shots {
    use super::*;
    use crate::World;
    use crate::arsenal::Shaft;
    use crate::land::{LAND, Spot};
    use crate::tuning::DT;
    use gem_matter::{GRAIN, V};

    #[test]
    fn a_shaft_chips_a_generated_roof_and_can_fly_into_the_saved_hole() {
        let land = World::above(LAND, crate::Delver::ALL[0]);
        let dungeon = World::lab_on(Floor::generate(0, 2, Default::default()));
        for (mut w, above) in [(land, true), (dungeon, false)] {
            w.mobs.clear();
            let (tile, grain, of) = (0..w.floor.tiles.len()).find_map(|i| {
                let f = &w.floor;
                let (x, y) = (i as i32 % f.w, i as i32 / f.w);
                if f.tiles[i] != Tile::Floor || f.deck_over(i).is_some() || f.door_at[i] >= 0 { return None; }
                if above {
                    if !f.cap_shaped(i) || f.room_at[i] != Spot::Gate as i16 { return None; }
                } else if f.room_at[i] < 0 || f.rooms[f.room_at[i] as usize].biome != Biome::Cistern { return None; }
                let (low, grains) = f.laid_roof_grains(x, y, true)?;
                let stride = (TILE * TILE) as usize;
                let high = low + (grains.len() / stride) as i32;
                let (u, v) = (TILE / 2, TILE / 2);
                let at = |z| grains.get((z - low) as usize * stride + (v * TILE + u) as usize).copied().flatten();
                if !above && (low..0).any(|z| at(z).is_some()) { return None; }
                let z = if above { (0..high).rev().find(|&z| at(z).is_some())? } else { 0 };
                let of = at(z)?;
                if crate::crumbs::settles_as(of).is_none() || at(z + if above { -1 } else { 1 }) != Some(of) { return None; }
                Some((i, [x * TILE + u, y * TILE + v, z], of))
            }).expect("a laid cap with a clear approach and two grains of the same material");
            let [u, v, z] = grain;
            let (x, y) = ((u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN);
            let soffit = w.floor.roof_was(tile);
            let point = [x, y, soffit + (z as f32 + 0.5) * GRAIN];
            let inward = if above { -1. } else { 1. };
            let deeper = [x, y, point[2] + inward * GRAIN];
            let start = V(x, y, point[2] - inward * GRAIN * 1.3);
            let shoot = |w: &mut World| {
                w.player.arms.shot.push(Shaft { at: start, v: V(0., 0., inward * GRAIN * 1.5 / DT),
                    head: crate::arsenal::shafts::BOLT, left: 3., damage: 2, rune: None });
                w.shafts_step();
            };
            let stone = |w: &World| w.floor.roof_grains(tile as i32 % w.floor.w, tile as i32 / w.floor.w)
                .unwrap().into_iter().flatten().filter(|&s| s == of).count();
            let (had, loose) = (stone(&w), w.grains.len());
            assert_eq!(w.floor.stands_at(point).unwrap().0.of, of);
            shoot(&mut w);
            assert!(w.shafts().is_empty(), "the intact roof stops the first shaft, above {above}");
            assert_eq!(w.floor.walls.roof_grain_cut(tile), &[grain]);
            assert_eq!(stone(&w), had - 1);
            assert_eq!(w.grains.len(), loose + 1);
            assert!(w.grains.last().is_some_and(|g| g.stuff == of && g.stays()));
            let mut w = World::resume(&w.save_exact()).expect("the exact roof cut survives a save");
            assert!(w.floor.stands_at(point).is_none());
            assert_eq!(w.floor.stands_at(deeper).unwrap().0.of, of);
            let bounds = w.floor.stands_in(point.map(|n| n - GRAIN), point.map(|n| n + GRAIN), true);
            assert!(bounds.at(point).is_none());
            shoot(&mut w);
            assert_eq!(w.shafts().len(), 1, "the second shaft enters the saved hole, above {above}");
            assert!((w.shafts()[0].at.2 - point[2]) * inward > 0.);
            assert_eq!(stone(&w), had - 1);
            w.audit().unwrap();
        }
    }
}
/// A paving field can come loose once its deepest cuts are spread through the flags.
fn failed_yard_flags((x, y): (i32, i32), beds: &[Bed], visible: &[Grain], cuts: &[[i32; 3]]) -> Option<(i32, [i32; Stuff::ALL.len()])> {
    let (a, b) = (x * TILE, y * TILE);
    let mut total = 0;
    let mut left = [0; Stuff::ALL.len()];
    let (mut exposed, mut deep) = (0, 0);
    for bed in beds.iter().filter(|bed| !bed.beam && bed.cut == Cut::Flat && bed.still != Still::Gone) {
        let (mut on, mut hit) = (0, 0);
        for u in bed.from[0].larger(a)..bed.to[0].smaller(a + TILE) {
            for v in bed.from[1].larger(b)..bed.to[1].smaller(b + TILE) {
                let own = visible[((v - b) * TILE + u - a) as usize].of.is_some_and(|(id, _)| id == bed.id);
                let depth = if own { Floor::paving_depth(cuts, u, v) } else { 0 };
                total += bed.thick.larger(depth);
                left[bed.of as usize] += (bed.thick - depth).max(0);
                if own {
                    on += 1;
                    hit += (depth > 0 && depth >= CHIP_DEPTH.smaller(bed.thick - 1)) as i32;
                }
            }
        }
        // Every flag that we can see must be loosened over its own face before it comes up.
        if hit * 2 < on { return None; }
        exposed += on;
        deep += hit;
    }
    (exposed > 0 && deep * 3 >= exposed * 2).then_some((total, left))
}

/// One that hangs loose: it has gone from what lies beside it on every side, the mortar is out, and it hangs lower by as much.
fn parted(g: Grain, b: &Bed, u: i32, v: i32, wide: i32) -> Grain {
    if wide == 0 { return g; }
    let (l, r, n, s) = (u - b.from[0], b.to[0] - 1 - u, v - b.from[1], b.to[1] - 1 - v);
    if g.of.is_none() || l.smaller(n) < (wide + 1) / 2 || r.smaller(s) < wide / 2 { return OPEN; }
    Grain { high: (g.high as i32 + wide).smaller(HIGH) as i8, ..g }
}
fn page(lay: &Lay, all: &[Bed], x: i32, y: i32, wide: &dyn Fn(&Bed) -> i32) -> Vec<Grain> {
    if all.is_empty() { return vec![]; }
    let mut out = vec![NOTHING; (TILE * TILE) as usize];
    let (a, c) = ([x, y].map(|t| t * TILE), [x, y].map(|t| (t + 1) * TILE));
    for (b, one) in all.iter().map(|b| (b, b.one())) { let wide = wide(b); let dice = std::array::from_fn(|k| hash(b.id as i32, k as i32, 0, 95)); for v in b.from[1].larger(a[1])..b.to[1].smaller(c[1]) { for u in b.from[0].larger(a[0])..b.to[0].smaller(c[0]) {
        // What hangs lowest hides what lies on it.
        let g = seen(lay, b, one.as_ref(), &dice, u, v);
        let g = if lay.look == Biome::Moss && b.of == Stuff::Stone && b.sort.is_none() && !matches!(b.still, Still::Loose | Still::Broken) { crate::courses::grown(b, g, u, v) } else { g };
        let g = parted(g, b, u, v, wide);
        let there = &mut out[((v - a[1]) * TILE + u - a[0]) as usize];
        if g.high > there.high { *there = g; }
    } } }
    for g in &mut out { if *g == NOTHING { *g = GAP; } }
    if !lay.roof && let Some(r) = lay.room && let Some(strip) = lay.f.strip(r) {
        strip.inlay(&mut out, x, y, lay.f.w);
    }
    let tile = (y * lay.f.w + x) as usize;
    for &[u, v, deep] in lay.f.walls.paving_cut(tile, lay.roof) {
        let g = &mut out[((v - a[1]) * TILE + u - a[0]) as usize];
        g.high = g.high.saturating_sub((deep * PART) as i8);
        if !lay.roof && lay.f.yard_surface(tile) && let Some((id, _)) = g.of
            && all.iter().any(|bed| bed.id == id && deep >= bed.thick) {
            let [x, y] = [u, v].map(|p| (p as f32 + 0.5) * gem_matter::GRAIN);
            let exposed = lay.f.ground[tile] - (deep as f32 + 0.5) * gem_matter::GRAIN;
            g.of = Some((id, lay.f.yard_material(x, y, exposed)));
            g.high = (-deep * PART) as i8;
        }
    }
    out
}

#[test]
fn a_courtyard_cut_exposes_backing_in_only_the_struck_grain_column() {
    use crate::{Delver, World};
    use gem_matter::GRAIN;

    let mut w = World::above(7, Delver::ALL[0]);
    let (a, b, wide, high) = crate::land::YARD;
    let (x, y, tile, grain, thick) = (b + 2..b + high - 2).flat_map(|y| (a + 2..a + wide - 2).map(move |x| (x, y))).find_map(|(x, y)| {
        let f = &w.floor;
        let tile = (y * f.w + x) as usize;
        if !f.yard_paving(tile) || f.heaps.on(tile) { return None; }
        let face = f.flags_seen(x, y);
        f.flags(x, y).into_iter().filter(|bed| bed.of == Stuff::Stone && !bed.beam && bed.thick > CHIP_DEPTH).find_map(|bed| {
            (1..TILE - 2).flat_map(|v| (1..TILE - 2).map(move |u| (u, v))).find(|&(u, v)| {
                [u, u + 1].into_iter().all(|u| face.get((v * TILE + u) as usize).is_some_and(|g| g.of == Some((bed.id, bed.of))))
            }).map(|grain| (x, y, tile, grain, bed.thick))
        })
    }).expect("an adjacent pair of columns in one generated flag");
    let (u, v) = (x * TILE + grain.0, y * TILE + grain.1);
    let (px, py) = ((u as f32 + 0.5) * GRAIN, (v as f32 + 0.5) * GRAIN);
    let top = w.floor.bed(tile);
    let mut splinters = 0;
    let mut removed = 0;
    for _ in 0..3 {
        removed += w.cut_paving((x, y), false, |a, b, _| if (a, b) == (u, v) { CHIP_DEPTH } else { 0 }, &mut splinters)[Stuff::Stone as usize];
    }
    assert_eq!(removed, thick);
    let expected = top - thick as f32 * GRAIN;
    let mut saved = World::resume(&w.save_exact()).expect("the through-cut saves at its full depth");
    for w in [&w, &saved] {
        let f = &w.floor;
        assert_eq!(f.bed(tile), top, "the paved tile stays in place");
        assert_eq!(f.ground_at(px, py), expected);
        assert_eq!(f.ground_at(px + GRAIN, py), top);
        assert!(f.stands_at([px, py, expected + GRAIN * 0.5]).is_none());
        assert_eq!(f.stands_at([px + GRAIN, py, expected + GRAIN * 0.5]).unwrap().0.of, Stuff::Stone);
        let backing = f.yard_material(px, py, expected - GRAIN * 0.5);
        assert_eq!(f.stands_at([px, py, expected - GRAIN * 0.5]).unwrap().0.of, backing);
        assert_eq!(w.floor_impact_stuff(px, py, Stuff::Stone), backing);
        assert_eq!(f.flags_seen(x, y)[(grain.1 * TILE + grain.0) as usize].of.unwrap().1, backing);
    }

    let mut blasted = saved.clone();
    let shock = blasted.shove(px, py, 0.42);
    blasted.blast_terrain(&shock, expected + 0.02, Default::default());
    let blown = blasted.floor.bare_at(px, py);
    assert!(blown < expected, "the blast reaches the soil through the existing cut");
    assert_eq!(blasted.floor.bed(tile), top, "the local blast leaves the laid surface standing");
    assert!(blasted.floor.bare_at(px + GRAIN, py) > expected, "the intact column takes its hit as flagstone");
    let restored = World::resume(&blasted.save_exact()).expect("the blast's cut saves");
    assert_eq!(restored.floor.bare_at(px, py), blown);

    saved.lab_stand(px + 0.8, py);
    saved.lab_pick();
    saved.sim.pitch = -1.;
    assert!(saved.floor_hewn(px, py, 8), "the pick strikes the exposed backing");
    let deeper = saved.floor.ground_at(px, py);
    assert!(deeper <= expected - GRAIN * 0.9);
    assert!(saved.floor.stands_at([px, py, expected - GRAIN * 0.5]).is_none());
    assert_eq!(saved.floor.ground_at(px + GRAIN, py), top);
    assert_eq!(saved.underfoot(px, py).stuff, saved.floor.yard_material(px, py, deeper - GRAIN * 0.5));
    let cell = saved.pools.cell(px, py);
    let drop = 0.01;
    assert_eq!(saved.flow_enter(cell, Stuff::Water, drop), drop);
    let water = saved.pools.cells[saved.pools.place(cell).unwrap()];
    assert_eq!(saved.pool_paving_mask(&water).unwrap().count_ones(), 1, "water only covers the excavated column");
    assert!(saved.pool_touch(px, py).is_some());
    assert!(saved.pool_touch(px + GRAIN, py).is_none());
    let saved = World::resume(&saved.save_exact()).expect("both the backing cut and shallow pool save");
    assert_eq!(saved.floor.ground_at(px, py), deeper);
    assert!(saved.pool_touch(px, py).is_some());
}

#[test]
fn courtyard_flags_release_their_remaining_grains_after_repeated_cuts() {
    use crate::{Delver, World};
    use gem_matter::GRAIN;

    let mut w = World::above(7, Delver::ALL[0]);
    let (a, b, wide, high) = crate::land::YARD;
    let (x, y, tile) = (b + 2..b + high - 2).flat_map(|y| (a + 2..a + wide - 2).map(move |x| (x, y))).find_map(|(x, y)| {
        let f = &w.floor;
        let tile = (y * f.w + x) as usize;
        if !f.yard_paving(tile) || !f.yard_paving(tile - 1) || f.heaps.on(tile) { return None; }
        let visible = f.flags_seen(x, y);
        let stone = |cols: std::ops::Range<i32>| visible.iter().enumerate().any(|(i, g)|
            cols.contains(&(i as i32 % TILE)) && g.of.is_some_and(|(_, of)| of == Stuff::Stone));
        (!visible.is_empty() && stone(0..TILE / 3) && stone(TILE * 2 / 3..TILE)).then_some((x, y, tile))
    }).expect("a stretch of generated courtyard pavement with more than one striking position");
    let volume = |f: &Floor, x: i32, y: i32| {
        let overlap = |lo: i32, hi: i32, p: i32| (hi.smaller((p + 1) * TILE) - lo.larger(p * TILE)).max(0);
        f.flags(x, y).into_iter().filter(|b| b.still != Still::Gone && !b.beam).map(|b| {
            assert_eq!(b.of, Stuff::Stone);
            b.thick * overlap(b.from[0], b.to[0], x) * overlap(b.from[1], b.to[1], y)
        }).sum::<i32>()
    };
    let flag = volume(&w.floor, x, y);
    let next = volume(&w.floor, x - 1, y);
    assert!(flag > 0 && next > 0);
    let top = w.floor.bed(tile);
    let holes = w.links().holes.len();
    let spot = (x as f32 + 0.5, y as f32 + 0.5);
    let cut = |w: &mut World, lo, hi| {
        let mut splinters = 0;
        w.cut_paving((x, y), false, |u, _, of| {
            if (lo..hi).contains(&(u - x * TILE)) && of == Stuff::Stone { CHIP_DEPTH } else { 0 }
        }, &mut splinters)[Stuff::Stone as usize]
    };
    let mut removed = cut(&mut w, 0, TILE / 3);
    assert!(removed > 0 && removed < flag);
    assert_eq!(w.floor.bed(tile), top, "the first strike leaves the flags in place");
    let mut w = World::resume(&w.save_exact()).expect("the scarred courtyard loads");
    for _ in 0..3 {
        for u in [TILE / 3, 2 * TILE / 3, 0] {
            removed += cut(&mut w, u, u + TILE / 3);
        }
        if w.floor.yard_backing(tile) { break; }
    }
    assert!(w.floor.yard_backing(tile), "deep damage over the flags exposes the backing");
    assert_eq!(removed, flag, "only the remaining flag grains are released at failure");
    assert!((top - w.floor.bed(tile) - flag as f32 * GRAIN.raised(3)).abs() < 1e-5);
    assert_eq!(w.floor.ground_at(spot.0, spot.1), w.floor.bed(tile), "the neighboring flags do not fill in the cut");
    assert_eq!(volume(&w.floor, x - 1, y), next, "the neighboring flag keeps its volume");
    assert!(w.floor.walls.paving_cut(tile, false).is_empty());
    assert_eq!(w.links().holes.len(), holes, "clearing flags does not open a shaft");
    let restored = World::resume(&w.save_exact()).expect("the exposed backing loads");
    assert_eq!(restored.floor.bed(tile), w.floor.bed(tile));
    assert!(restored.floor.yard_backing(tile));
    assert_eq!(restored.soil_bed(tile), w.soil_bed(tile));
    assert!(restored.soil_bed(tile).is_some());
    let check = |w: &World| {
        let f = &w.floor;
        let survey = crate::lie::Whole::new(w.seed, f);
        let mut earth = false;
        let mut rock = false;
        for n in 1..=64 {
            let z = (crate::lie::cell(f.bed(tile)) - n) as f32 / crate::tuning::lie::CELLS as f32 + 0.125;
            if z >= f.bed(tile) { continue; }
            let at = [spot.0, spot.1, z];
            let piece = f.stands_at(at).expect("backing stays solid below the excavation").0;
            let of = survey.ground_of(f.place, at).expect("the survey has the same backing").stuff();
            assert_eq!(piece.of, of, "point and survey disagree at {at:?}");
            assert_eq!(piece.of, f.yard_material(at[0], at[1], at[2]));
            earth |= of == Stuff::Earth;
            rock |= of != Stuff::Earth;
        }
        assert!(earth && rock, "both generated layers remain in the backing after the flags are gone");
    };
    check(&w);
    check(&restored);
}

#[test]
fn a_harder_strike_reaches_more_paving_grains() {
    let before = crate::World::lab_on(Floor::generate(0, 1, crate::map::Options::default()));
    let cuts = |power| {
        let mut w = before.clone();
        assert!(w.paving_hewn(41.5, 13.125, false, Stuff::Wood, power, 0.));
        w.floor.paving_cuts().map(|(_, _, g)| g.len()).sum::<usize>()
    };
    let (light, heavy) = (cuts(0.03), cuts(0.75));
    assert!(heavy > light * 2, "light {light}, heavy {heavy}");
}

#[test]
fn a_board_chips_as_wood_even_under_an_earth_mark() {
    use crate::{World, map::Options};
    use gem_matter::GRAIN;

    let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
    let f = &w.floor;
    let (tile, mark, wood, untouched) = (0..f.tiles.len()).find_map(|i| {
        if f.tiles[i] != Tile::Floor || crate::picks::shuts(f, i) || f.lining_at(i).is_some()
            || f.steps_in(i).is_some() || f.deck_over(i).is_some() || f.heaps.on(i) { return None; }
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        let lay = f.laid(x, y, false)?;
        let beds = &lay.beds(x, y);
        let seen = lay.seen(x, y);
        let grains = |of| seen.iter().enumerate().filter_map(move |(k, g)| {
            let (id, face) = g.of?;
            if face != of { return None; }
            let (a, b) = (x * TILE + k as i32 % TILE, y * TILE + k as i32 / TILE);
            beds.iter().any(|bed| bed.id == id && bed.of == Stuff::Wood && bed.still != Still::Gone
                && bed.cut == Cut::Flat && bed.thick > 1 && bed.holds(a, b)).then_some((a, b))
        });
        let mark = grains(Stuff::Earth).next()?;
        let mut wood = grains(Stuff::Wood);
        Some((i, mark, wood.next()?, wood.next()?))
    }).expect("generated floorboards with earth showing in their joints");
    let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
    let at = |(a, b)| [(a as f32 + 0.5) * GRAIN, (b as f32 + 0.5) * GRAIN, w.floor.ground[tile] - GRAIN * 0.5];
    let (mark_at, wood_at, untouched_at) = (at(mark), at(wood), at(untouched));
    for at in [mark_at, wood_at, untouched_at] {
        assert_eq!(w.floor.stands_at(at).expect("a board occupies the column").0.of, Stuff::Wood);
    }
    let mut splinters = 2;
    let removed = w.cut_paving((x, y), false, |a, b, of| {
        if (a, b) != mark && (a, b) != wood { return 0; }
        assert_eq!(of, Stuff::Wood, "the cut must work against the board at ({a}, {b})");
        1
    }, &mut splinters);
    assert_eq!(removed[Stuff::Earth as usize], 0);
    assert_eq!(removed[Stuff::Wood as usize], 2);
    assert_eq!(removed.iter().sum::<i32>(), 2);
    let loaded = World::resume(&w.save_exact()).expect("the chipped boards save");
    for w in [&w, &loaded] {
        assert!(w.floor.stands_at(mark_at).is_none());
        assert!(w.floor.stands_at(wood_at).is_none());
        assert_eq!(w.floor.stands_at(untouched_at).expect("the neighbor is uncut").0.of, Stuff::Wood);
    }
}

#[test]
fn a_chip_in_paving_is_air_in_the_picture_and_the_world() {
    use crate::{World, map::Options, nav};
    use gem_matter::GRAIN;
    let before = World::lab_on(Floor::generate(0, 1, Options::default()));
    for roof in [false, true] {
        let mut w = before.clone();
        let (x, y, u, v, of, old) = (0..w.floor.tiles.len()).find_map(|i| {
            if w.floor.tiles[i] != Tile::Floor || crate::picks::shuts(&w.floor, i) || w.floor.lining_at(i).is_some()
                || w.floor.steps_in(i).is_some() || w.floor.deck_over(i).is_some() { return None; }
            let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            let lay = w.floor.laid(x, y, roof)?;
            let beds = lay.beds(x, y);
            let seen = lay.seen(x, y);
            (7..17).flat_map(|u| (7..17).map(move |v| (u, v))).find_map(|(u, v)| {
                let old = *seen.get((v * TILE + u) as usize)?;
                let (id, of) = old.of?;
                (beds.iter().any(|b| b.id == id && b.of == of && b.still != Still::Gone && b.cut == Cut::Flat && !b.beam && b.thick > 1)
                    && crate::crumbs::settles_as(of).is_some()).then_some((x, y, u, v, of, old))
            })
        }).expect("generated paving with a solid exposed face");
        let (px, py) = ((x * TILE + u) as f32 * GRAIN + GRAIN / 2., (y * TILE + v) as f32 * GRAIN + GRAIN / 2.);
        let i = w.floor.idx(px, py);
        let z = if roof { w.floor.ceil[i] } else { w.floor.ground[i] };
        let inward = if roof { 1. } else { -1. };
        let point = [px, py, z + inward * GRAIN * 0.5];
        let a = (px, py, z - inward * 0.20);
        let b = (px, py, point[2]);
        assert!(w.floor.stands_at(point).is_some());
        if w.floor.tall { assert!(nav::shot(&w.floor, a, (0., 0., inward), 0.25).line() < 0.24); }
        assert!(w.paving_hewn(px, py, roof, of, 0.08, 0.));
        let kept = World::save_unpack(&w.save_pack()).0.expect("the paving recess survives reload");
        for w in [&w, &kept] {
            let new = w.floor.laid(x, y, roof).unwrap().seen(x, y);
            assert_eq!(new[(v * TILE + u) as usize].high, old.high - PART as i8);
            assert_eq!(new[0], before.floor.laid(x, y, roof).unwrap().seen(x, y)[0]);
            assert!(w.floor.stands_at(point).is_none());
            let low = [point[0] - GRAIN, point[1] - GRAIN, point[2] - GRAIN];
            let high = [point[0] + GRAIN, point[1] + GRAIN, point[2] + GRAIN];
            assert!(w.floor.stands_in(low, high, true).at(point).is_none());
            assert!(w.floor.stands_at([px, py, z + inward * GRAIN * 1.5]).is_some());
            assert!(nav::shot(&w.floor, a, (0., 0., inward), (b.2 - a.2).abs()).line() > 0.21);
            let columns = w.floor.walls.paving_cut(i, roof);
            let side = (x * TILE + u..(x + 1) * TILE).find(|&a| Floor::paving_depth(columns, a, y * TILE + v) == 0).unwrap();
            let wall = nav::shot(&w.floor, (px, py, point[2]), (1., 0., 0.), 0.3).line();
            assert!((wall - (side as f32 * GRAIN - px)).abs() < 1e-5, "the ray meets the rim at the first uncut grain");
        }
    }
}
