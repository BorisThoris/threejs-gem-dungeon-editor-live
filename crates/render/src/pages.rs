//! What floors and roofs that were laid stone by stone look like, a texel for every grain: its colour out of its stuff and its lean out of
//! the heights about it, both as `paving` in core tells them. Nothing here is thought up. A room lies on the page as it lies on the
//! floor, a cell to a tile, so that a joint can be looked into from the next one; a wooden beam has as many side by side as it is long, and
//! what is of stone overhead is looked at through a box as large as itself. `fs` in level.wgsl reads them where a slab is marked `PAGED`.
//!
//! Where everything lies is settled at once (`follow`), and what is there a room at a time, the nearest first (`fill`).

use crate::level::{Slab, WALL};
use gem_core::map::{Biome, Floor};
use gem_core::paving::{Cut, Grain, OPEN, TILE};
use gem_core::tuning::paving::{DARK, JOINT};
use gem_matter::{GRAIN, Stuff};
use gem_matter::lay::{self, Laid, Lies, Of};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

/// With the kind in `meta[0]` of a slab: `pos[3]` says where on the page it is, see `Cell::code`.
pub(crate) const PAGED: u8 = 128;
/// Cells side by side: as many as every card has room for in one picture. And how many rows at the most, for the same reason.
pub const ACROSS: usize = 85;
pub const MOST: usize = 85;
/// And where a card has room for higher ones.
pub const TALL: usize = 170;
pub(crate) const N: usize = TILE as usize;
/// The page is a little wider and higher than its cells, for what lies past the edge of the last.
pub const SPARE: usize = 8;
pub const WIDE: usize = ACROSS * N + SPARE;
/// How many ever smaller copies there are, itself among them: a cell of 24 goes down to one of 3.
pub const LEVELS: u32 = 4;
/// What the ground's own height is written as, in quarters of a grain.
const LEVEL: f32 = 64.;
/// From this row on a code says how deep a box is that one looks into.
pub(crate) const BOX: u32 = 24;
/// Heights are counted from here, that none is less than nothing; and up to so far over it.
const UNDER: i32 = -8;
const UP_TO: i32 = 31;

/// A place on the page: which cell, from which of its rows on, and whether it lies there turned, its length along the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Cell { pub cell: u32, pub row: u32, pub turned: bool, pub quarter: u32 }
/// Whether a code says so of a box. A wall has a high row too, for that is where its top is, but lies turned.
pub(crate) fn boxed(code: f32) -> bool { let c = code.max(0.) as u32; c & 1 == 0 && c / 2 & 31 >= BOX }
/// Fourteen bits cover even the tall page. The next ones say which quarter of
/// a cell this tile occupies, or zero when it takes the whole cell.
const CELLS: u32 = 1 << 14;
impl Cell {
    pub fn code(self) -> f32 { ((self.cell + self.quarter * CELLS) * 64 + self.row * 2 + self.turned as u32) as f32 }
    #[cfg(test)]
    fn corner(self) -> (usize, usize) {
        let q = self.quarter.saturating_sub(1) as usize;
        (self.cell as usize % ACROSS * N + q % 2 * N / 2, self.cell as usize / ACROSS * N + q / 2 * N / 2)
    }
}

/// A part of the page: its first cell, from which tile on, and how many each way.
#[derive(Clone, Copy)]
struct Block { cell: usize, from: (i32, i32), size: (usize, usize), scale: usize }
impl Block {
    fn address(&self, x: i32, y: i32) -> u32 {
        let (u, v) = ((x - self.from.0) as usize, (y - self.from.1) as usize);
        let quarter = if self.scale == 1 { 0 } else { 1 + u % 2 + 2 * (v % 2) };
        (self.cell + v / self.scale * ACROSS + u / self.scale) as u32 + quarter as u32 * CELLS
    }
}
/// What has to be sent of it: from which grain on, and how many each way. All of it can be halved three times.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part { pub at: (usize, usize), pub size: (usize, usize) }

/// What a tile was when its stones were last looked at. As long as that is so of a whole room, they are the same.
#[derive(Clone, Copy, PartialEq, Default)]
struct Was { ground: f32, ceil: f32, open: bool, wall: bool, tile: u8, /// Whether its stone is held by nothing, and then whether it is cracked.
    loose: Option<bool> }

/// Something that hangs under a roof: from where to where on the plan and how deep, in grains.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Hangs { pub from: [i32; 2], pub to: [i32; 2], pub deep: i32, /// Its first cell, if it is of wood: its rows there are one side of it from the top down, what is under it, and the other side. Of stone it is on the roof's page.
    pub wood: Option<u32>, pub tree: u32, pub area: Area, /// Which way it goes: 0 east and west, 1 north and south.
    pub way: usize, /// Whether one can look at its first end and at its last, and where fire was at it, if any was.
    pub ends: [bool; 2], pub burnt: Option<Burnt>, /// Hewn there, down to wood that nobody has seen yet.
    pub fresh: bool }
impl Hangs {
    pub fn broad(&self) -> i32 { self.to[1 - self.way] - self.from[1 - self.way] }
}
/// How black it is, 0 to 15, about which grain of the plan, and how far to both sides.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Burnt { pub much: u8, pub about: i32, pub far: i32 }

/// The stones of an area as they lie, with room about them for as much as a grain takes light from. Its rows of tiles are laid one after the other, from
/// where somebody stands outwards, and each is on the card as soon as it is done, that nobody stands on nothing.
struct Look { roof: bool, area: Area, block: Block, all: Vec<Dot>, high: Vec<i16>, /// The tiles of each row that nobody has looked at yet.
    left: Vec<Vec<(i32, i32)>>, /// In which order the rows go, how many are done, and how many rows of grains of the next.
    order: Vec<usize>, rows: usize, grains: usize, /// Where feet go in the rooms it is of, so that it is worked out once.
    ways: HashMap<i16, Vec<Vec<[i32; 2]>>>, /// Out of doors, and its edge has not been carried on yet.
    open: bool }
/// How many rows of grains are coloured in one go.
const STRIP: usize = 4;
/// Within so many tiles of whoever looks, which is as far as he sees well, a picture lays as much as it may, and further off only one part in so many: it is
/// there long before he is.
const NEAR: f32 = 20.;
pub(crate) const FAR: usize = 8;
/// In a run a room that nobody can look into is not laid before somebody is within so many tiles of it. One he can look into is, however far off it is.
const BESIDE: f32 = 8.;
/// How far one looks, and in how many directions.
const LOOKS: i32 = 64;
const WAYS: i32 = 256;
const ROUND: usize = 5;
/// How many tiles of flags one of open country takes as long as.
const WILD: usize = 4;
const NONE: i16 = i16::MIN;
/// Rows that stay free between what was built and the faces of caves.
const CAVE_MARGIN: usize = 6;
/// And with fewer rows than this left under all that was built, those get the holes between the rooms as well.
const CAVES: usize = 45;
/// So many rows no room may have on a floor with a cave: the highest rock there is goes in, and a little.
const KEPT: usize = 4;

/// Whose a cell is: nobody's; a room's, with the free row and the free cells before it; just past a room; a beam's.
#[derive(Clone, Copy, PartialEq)]
enum By { None, Room, Rim, Beam }

/// A room by its number, or as much of a passage as goes one way, by one of its tiles.
/// `WALLS` and the side it is on: a wall as long as it is straight.
pub(crate) type Area = (u8, usize);
pub(crate) const ROOM: u8 = 0;
const PASSAGE: u8 = 1;
const WALLS: u8 = 2;

#[derive(Default)]
pub struct Pages { was: Vec<Was>, of: HashMap<(bool, i32, i32), u32>, /// Where the floor of an area lies, and its roof.
    blocks: HashMap<(bool, Area), Block>, tiles: HashMap<Area, Vec<(i32, i32)>>, pub(crate) hangs: Vec<Hangs>,
    /// Top cell and world height of each wall beside an open tile.
    faces: HashMap<(i32, i32, usize), (u32, i32)>,
    /// What each cell is taken by, how many rows are in use, and whether there was no room left for something.
    taken: Vec<By>, /// No row before this one has room for a beam of so many cells: what is taken stays taken.
    past: Vec<usize>, rows: usize, /// So many of the last are for a cave, if there is one.
    kept: usize, /// How many there may be on this card, or 0 for `MOST`.
    pub most: usize, full: bool, compact: u8, /// The beams somebody has touched, what one sees of those of each room in a number, and of all of them.
    beams: Vec<gem_core::beams::Beams>, looks: BTreeMap<usize, u32>, was_looks: BTreeMap<usize, u32>, pub(crate) beamed: u32,
    /// Ground that nobody laid, which comes before all else on the page.
    pub(crate) fields: crate::fields::Fields,
    gives: Vec<((i32, i32), i32)>, cracked: u32, changed_walls: HashSet<(i32, i32, usize)>,
    /// How far joints of roofs stand open, by tile, and how far they did when they were last looked at.
    parted: BTreeMap<usize, u8>, was_parted: BTreeMap<usize, u8>,
    was_cuts: BTreeMap<(bool, usize), u64>,
    /// Which have still to be looked at.
    todo: Vec<(bool, Area)>, /// Only what is in sight or close by is laid, for somebody walks about. Else all of it is, sooner or later.
    pub walks: bool, /// Which tiles were in sight of where he has been, and in which tile he was last.
    sight: Vec<bool>, stood: Option<(i32, i32)>, /// Whether anything in sight is still to be laid.
    pub bare: bool, /// How many levels were built, this one among them.
    pub built: u32, /// And what is being looked at.
    now: Option<Look>, /// Colour; then lean, height and glow. Row after row.
    pub sides: [Vec<[u8; 4]>; 2], /// What the card does not have yet, and all there is.
    pub fresh: Vec<Part>, pub all: Vec<Part> }

/// What a grain on the page may be, and how much lighter than its tone.
const KINDS: [(Of, f32); 15] = [(Of::Stone, 0.), (Of::Wood, 0.), (Of::Iron, 0.), (Of::Earth, 0.), (Of::Slime, 0.), (Of::Dark, -0.6), (Of::Mortar, -0.6), (Of::Wood, -OVERHEAD),
    (Of::Tile, 0.), (Of::Brick, 0.), (Of::Bone, 0.), (Of::Mortar, 0.), (Of::Soot, 0.), (Of::Glow, 0.), (Of::Pale, 0.)];
/// One of those, and its tone and height in quarters.
#[derive(Clone, Copy)]
struct Dot { kind: u8, tone: i8, high: i8 }
fn of(g: &Grain, roof: bool, look: Biome) -> Dot {
    let kind = match g.of { Some((_, s)) => match s { Stuff::Wood => if roof { 7 } else { 1 }, Stuff::Iron => 2, Stuff::Earth => 3, Stuff::Creeper => 4,
        Stuff::Brick if look == Biome::Cistern => 8, Stuff::Brick => 9, Stuff::Bone => 10, Stuff::Lime => 11, Stuff::Ash => 12,
        Stuff::Ember => 13, _ if matches!(look, Biome::Cistern | Biome::Bone) => 14, _ => 0 }, None => if g.high == OPEN.high || g.tone as i32 <= -DARK { 5 } else { 6 } };
    Dot { kind, tone: g.tone, high: g.high }
}
/// How a lean is written, and how much a grain leans for so many quarters that one side of it is higher than the other, each no more than 12 from its own.
fn lean(k: f32) -> u8 { ((k * 16.).round() * 8. + 128.).clamp(0., 255.) as u8 }
const STEEP: i32 = 12;
struct Ink { shades: lay::Shades, leans: Vec<[u8; 2]> }
fn ink() -> &'static Ink {
    static ALL: std::sync::OnceLock<Ink> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let side = 4 * STEEP + 1;
        let leans = (0..side * side).map(|k| {
            let (x, y) = (k % side - 2 * STEEP, k / side - 2 * STEEP);
            let two = |d: i32| { let a = d.clamp(-STEEP, STEEP); (a as f32 / 4., (a - d) as f32 / 4.) };
            let ((w, e), (s, n)) = (two(x), two(y));
            let g = lay::seen(Lies { of: Of::Stone, high: 0., tone: 0. }, |i, j| match (i, j) { (-1, 0) => w, (1, 0) => e, (0, -1) => s, (0, 1) => n, _ => 0. });
            [lean(g.normal[0]), lean(g.normal[1])]
        }).collect();
        Ink { shades: lay::Shades::new(&KINDS), leans }
    })
}

pub(crate) fn page_key(a: u32, tile: u32) -> u32 { (a ^ tile).wrapping_mul(0x0100_0193) }

impl Pages {
    pub fn rows(&self) -> usize { self.rows.max(self.fields.deep().div_ceil(N)) }
    /// Where the floor of a tile is on the page, or the roof over it. None: nobody laid any there.
    pub(crate) fn at(&self, roof: bool, x: i32, y: i32) -> Option<Cell> { self.of.get(&(roof, x, y)).map(|c| Cell { cell: *c % CELLS, row: 0, turned: false, quarter: *c / CELLS }) }

    /// Whether what lies there is on the page by now, if anything does.
    #[cfg(test)]
    pub(crate) fn laid(&self, roof: bool, x: i32, y: i32) -> bool { self.at(roof, x, y).is_none_or(|c| { let (u, v) = c.corner(); self.sides[0][v * WIDE + u][3] == 255 }) }
    /// The faces of a wall that are on the page are drawn from there.
    pub(crate) fn wall(&self, slabs: &mut [Slab], (x, y): (i32, i32), k: usize) {
        let Some(c) = self.wall_face(x, y, k) else { return };
        for s in slabs.iter_mut().filter(|s| s.meta[0] & 15 == WALL + k as u8 && s.meta[3] == 0) { s.meta[0] |= PAGED; s.pos[3] = c.code(); }
    }
    /// Where the wall beside a tile is: the cell at its top, and in the place of a row how high that is in the world, counted from `UNDER`.
    pub(crate) fn wall_face(&self, x: i32, y: i32, k: usize) -> Option<Cell> {
        self.faces.get(&(x, y, k)).map(|(cell, high)| Cell { cell: *cell, row: (high - UNDER) as u32, turned: true, quarter: 0 })
    }

    /// Which walls are cracked through, and how far gone each is. Before `follow`.
    pub fn cracks_are(&mut self, all: &[gem_core::building::Weak]) {
        let state = |w: &gem_core::building::Weak| ((w.x, w.y), gem_core::facing::gapes(w));
        if self.gives.iter().copied().eq(all.iter().map(state)) { return; }
        let gives: Vec<_> = all.iter().map(state).collect();
        // A stone can extend one tile to either side. Queue only the affected wall runs.
        for &((x, y), _) in gives.iter().filter(|w| !self.gives.contains(w)).chain(self.gives.iter().filter(|w| !gives.contains(w))) {
            for (k, (dx, dy)) in gem_core::building::SIDES.into_iter().enumerate() {
                for on in -1..=1 { self.changed_walls.insert((x + dx + on * dy, y + dy + on * dx, k)); }
            }
        }
        self.cracked = gives.iter().fold(0u32, |a, ((x, y), g)| page_key(a, (y << 12 ^ x << 4 ^ g) as u32));
        self.gives = gives;
    }
    /// The beams of the rooms where they are not as they were built. Before `follow`.
    pub fn beams_are(&mut self, all: &[gem_core::beams::Beams]) {
        let looks: BTreeMap<usize, u32> = all.iter().filter(|b| !b.spars.is_empty()).map(|b| (b.room, crate::joists::look(b))).collect();
        if looks == self.looks { return; }
        self.beamed = looks.iter().fold(0u32, |a, (r, l)| page_key(a, *r as u32) ^ l);
        (self.beams, self.looks) = (all.to_vec(), looks);
    }
    /// How far the joints of each roof stand open. Before `follow`.
    pub fn parts(&mut self, all: BTreeMap<usize, u8>) { self.parted = all; }
    /// Something other than the floor itself that is to be seen on the page, in a number.
    pub fn told(&self) -> u32 { self.parted.iter().fold(self.beamed ^ self.cracked, |a, (i, k)| page_key(a, (*i as u32) << 3 | *k as u32)) }

    /// The cells in which rooms and beams lie.
    #[cfg(test)]
    pub(crate) fn texels(&self) -> HashSet<(usize, usize)> {
        let rooms = self.blocks.values().flat_map(|b| (0..b.size.0 * b.size.1).map(move |k| b.cell + k / b.size.0 / b.scale * ACROSS + k % b.size.0 / b.scale));
        let beams = self.hangs.iter().filter_map(|h| h.wood.map(|c| (c as usize, h))).flat_map(|(c, h)| (0..((h.to[h.way] - h.from[h.way]) as usize).div_ceil(N)).map(move |k| c + k));
        rooms.chain(beams).map(|c| (c % ACROSS, c / ACROSS)).collect()
    }
    fn most(&self) -> usize { if self.most == 0 { MOST } else { self.most } }
    /// Where a face of open country lies. See `Fields::face`.
    pub(crate) fn face(&mut self, face: crate::fields::Face) -> [u8; 4] {
        if !self.fields.open() && self.fields.asks() && self.most() < self.rows + CAVES { let holes = self.holes(); self.fields.gets(holes); }
        // Below ground a room may still want more rows than it has.
        let below = if self.fields.open() { self.rows } else { (self.rows + CAVE_MARGIN).min(self.most() - self.kept).max(self.rows) };
        let ends = self.fields.face(face, below * N + SPARE, self.most() * N);
        let all = (self.fields.deep() + SPARE) * WIDE;
        for s in &mut self.sides { if s.len() < all { s.resize(all, [0; 4]); } }
        ends
    }
    /// What the rooms have left free among themselves, for the faces of a cave on a card with a small page: a strip in each column of
    /// cells, from which row of texels to which. It is taken from now on.
    fn holes(&mut self) -> Vec<(usize, usize, usize)> {
        let mut out = vec![];
        for x in 0..ACROSS {
            let mut from = None;
            for y in 0..=self.rows {
                let free = y < self.rows && self.taken.get(y * ACROSS + x) == Some(&By::None);
                if free { from = from.or(Some(y)); self.taken[y * ACROSS + x] = By::Room; } else if let Some(a) = from.take() { out.push(((x * N).next_multiple_of(gem_core::sod::LUMPS as usize), a * N, y * N)); }
            }
        }
        out
    }
    /// The first place where so many cells side by side are free and so many rows of them, or none if the page is full.
    fn give(&mut self, w: usize, h: usize, beam: bool) -> Option<usize> {
        if self.taken.is_empty() { self.taken = vec![By::None; ACROSS * self.most()]; self.past.clear(); }
        self.past.resize(ACROSS + 1, 0);
        let first = if beam && h == 1 { self.past.get(w).copied().unwrap_or(0) } else { 0 };
        // Faces of the land lie below all that was built, and nothing may be laid over them: then all of it is laid anew.
        let most = self.fields.first().map_or(self.most(), |f| f / N).min(self.most() - self.kept);
        let is = |x: usize, y: usize| self.taken[y * ACROSS + x];
        // A room goes on a little past its last row and its last cell, and there no beam may lie.
        let fits = |x: usize, y: usize| if beam { (x..x + w).all(|a| is(a, y) == By::None) } else {
            (y..y + h).all(|b| (x..x + w).all(|a| matches!(is(a, b), By::None | By::Rim)))
                && (x..=x + w).all(|a| a == ACROSS || y + h == most || is(a, y + h) != By::Beam) && (y..y + h).all(|b| x + w == ACROSS || is(x + w, b) != By::Beam)
        };
        let Some((x, y)) = (first..(most + 1).saturating_sub(h)).find_map(|y| (0..(ACROSS + 1).saturating_sub(w)).find(|x| fits(*x, y)).map(|x| (x, y))) else { self.full = true; return None };
        if beam && h == 1 { for p in &mut self.past[w..] { *p = (*p).max(y); } }
        for b in y..(y + h + !beam as usize).min(most) { for a in x..(x + w + !beam as usize).min(ACROSS) {
            let t = &mut self.taken[b * ACROSS + a];
            if beam { *t = By::Beam; } else if b < y + h && a < x + w { *t = By::Room; } else if *t == By::None { *t = By::Rim; }
        } }
        self.rows = self.rows.max(y + h);
        let all = (self.rows * N + SPARE) * WIDE;
        for s in &mut self.sides { if s.len() < all { s.resize(all, [0; 4]); } }
        Some(y * ACROSS + x)
    }
    fn put(&mut self, (u, v): (usize, usize), g: &Laid) {
        self.sides[0][v * WIDE + u] = [g.rgb[0], g.rgb[1], g.rgb[2], 255];
        self.sides[1][v * WIDE + u] = [lean(g.normal[0]), lean(g.normal[1]), (g.out / GRAIN * 4. + LEVEL).round().clamp(0., 255.) as u8, (g.glow * 15.).round() as u8 * 17];
    }

    /// Open country takes the first rows, and all that was built there lies below them.
    fn opens(&mut self, f: &Floor) {
        let rows = crate::fields::rows(crate::fields::Fields::takes(f));
        if rows == 0 { self.fields = Default::default(); return; }
        (self.taken, self.rows) = (vec![By::None; ACROSS * self.most()], rows);
        self.past.clear();
        // Its last row is free already: no room needs another above it.
        self.taken[..ACROSS * (rows - 1)].fill(By::Room);
        self.taken[ACROSS * (rows - 1)..ACROSS * rows].fill(By::Rim);
        let all = (rows * N + SPARE) * WIDE;
        for s in &mut self.sides { s.clear(); s.resize(all, [0; 4]); }
        self.fields.begin(f);
    }
    /// Settles where every room and passage lies of which anything is not as it was. `new`: this is another floor.
    pub fn follow(&mut self, f: &Floor, new: bool) { self.arrange(f, new, if new { 0 } else { self.compact }); }
    fn arrange(&mut self, f: &Floor, new: bool, compact: u8) {
        let mut now: Vec<Was> = (0..f.tiles.len()).map(|i| Was { ground: f.ground[i], ceil: f.ceil[i], open: f.tiles[i].open(), wall: f.tiles[i].open() && f.walls.at(i as i32 % f.w, i as i32 / f.w).is_some(), tile: f.tiles[i] as u8, loose: None }).collect();
        for t in &f.things { if let Some(l) = gem_core::ground::loose(t) { now[f.idx(t.x, t.y)].loose = Some(l); } }
        if new || now.len() != self.was.len() { *self = Pages { compact, gives: std::mem::take(&mut self.gives), cracked: self.cracked, sides: std::mem::take(&mut self.sides), beams: std::mem::take(&mut self.beams), looks: std::mem::take(&mut self.looks), parted: std::mem::take(&mut self.parted), beamed: self.beamed, most: self.most, fields: std::mem::take(&mut self.fields), walks: self.walks, built: self.built, ..Default::default() }; self.opens(f); }
        let other: Vec<Area> = self.looks.iter().map(|(r, l)| (*r, Some(l))).chain(self.was_looks.keys().map(|r| (*r, self.looks.get(r)))).filter(|(r, l)| self.was_looks.get(r) != *l).map(|(r, _)| (ROOM, r)).collect();
        self.was_looks.clone_from(&self.looks);
        let opened: Vec<(i32, i32)> = self.parted.iter().chain(&self.was_parted).filter(|(i, _)| self.parted.get(i) != self.was_parted.get(i)).map(|(i, _)| (*i as i32 % f.w, *i as i32 / f.w)).collect();
        self.was_parted.clone_from(&self.parted);
        let fingerprint = BuildHasherDefault::<DefaultHasher>::default();
        let cuts: BTreeMap<_, _> = f.paving_cuts().map(|(i, roof, g)| ((roof, i), fingerprint.hash_one(g))).collect();
        let chipped: HashSet<_> = cuts.keys().chain(self.was_cuts.keys()).filter(|k| cuts.get(k) != self.was_cuts.get(k)).copied().collect();
        self.was_cuts = cuts;
        if now == self.was && other.is_empty() && opened.is_empty() && chipped.is_empty() && self.changed_walls.is_empty() { return; }
        self.kept = if !f.is_land() && (0..now.len()).any(|i| f.wild(i as i32 % f.w, i as i32 / f.w)) { KEPT } else { 0 };
        for i in (0..now.len()).filter(|i| self.was.get(*i).is_some_and(|w| *w != now[*i])) { let (x, y) = (i as i32 % f.w, i as i32 / f.w); if f.is_land() { self.fields.moved(x, y); } else { self.fields.stirs(x, y); } }
        let id = |t: (i32, i32)| (t.1 * f.w + t.0) as usize;
        let mut areas = areas(f);
        // What is one with something else now is gone.
        let there: HashSet<Area> = areas.iter().map(|a| a.0).collect();
        self.tiles.retain(|a, _| there.contains(a));
        self.blocks.retain(|k, _| there.contains(&k.1));
        self.todo.retain(|k| there.contains(&k.1));
        if self.now.as_ref().is_some_and(|l| !there.contains(&l.area)) { self.now = None; }
        self.hangs.retain(|h| there.contains(&h.area));
        // The tallest first, for they lie side by side in rows; and what is long and thin after all of them.
        areas.sort_by_key(|(a, t)| (t[0].1 - t[t.len() - 1].1, *a));
        areas.retain(|(a, t)| self.was.is_empty() || self.tiles.get(a) != Some(t) || t.iter().any(|t| now[id(*t)] != self.was[id(*t)] || a.0 >= WALLS && self.changed_walls.contains(&(t.0, t.1, (a.0 - WALLS) as usize))));
        self.changed_walls.clear();
        self.faces.retain(|k, _| f.walled(k.0, k.1, k.2) && !areas.iter().any(|a| a.0.0 == WALLS + k.2 as u8 && a.1.contains(&(k.0, k.1))));
        self.was = now;
        self.stood = None;
        self.of.retain(|k, _| !areas.iter().any(|a| a.0.0 < WALLS && a.1.contains(&(k.1, k.2))));
        for roof in [false, true] { for (a, t) in areas.iter().filter(|a| a.0.0 < WALLS) { self.place(f, roof, *a, t); } }
        // Fit all the surfaces at full detail where there is room. Each compact tile
        // still gets its own grains and damage.
        let can_compact = new && !f.is_land() && compact < 2;
        if self.full && can_compact { return self.arrange(f, true, compact + 1); }
        for (a, t) in areas.iter().filter(|a| a.0.0 >= WALLS) { self.stand(f, *a, t); }
        let done: HashSet<Area> = areas.iter().map(|a| a.0).collect();
        for (a, t) in areas { if a.0 < WALLS { self.held(f, a, &t); } self.tiles.insert(a, t); }
        for a in other.into_iter().filter(|a| !done.contains(a)) { if let Some(t) = self.tiles.get(&a).cloned() { self.held(f, a, &t); } }
        // The tall page can give roof or floor space back to walls and timber.
        // On the small page keep the paving resolution chosen for its own space.
        if self.full && can_compact && self.most() > MOST { return self.arrange(f, true, compact + 1); }
        // A cut or an open joint only needs its own surface looked at again.
        for (&area, tiles) in self.tiles.iter().filter(|(a, _)| a.0 < WALLS) { for roof in [false, true] {
            let a = (roof, area);
            if !self.blocks.contains_key(&a) || self.todo.contains(&a) { continue; }
            if !(roof && opened.iter().any(|o| tiles.contains(o)) || !chipped.is_empty() && tiles.iter().any(|p| chipped.contains(&(roof, id(*p))))) { continue; }
            if self.now.as_ref().is_some_and(|l| (l.roof, l.area) == a) { self.now = None; }
            self.todo.push(a);
        } }
        // Much has been laid anew: all of it once more, and close together.
        if self.full && !new && !done.is_empty() { self.follow(f, true); }
    }
    fn place(&mut self, f: &Floor, roof: bool, area: Area, tiles: &[(i32, i32)]) {
        let id = |t: (i32, i32)| (t.1 * f.w + t.0) as usize;
        self.todo.retain(|t| *t != (roof, area));
        if self.now.as_ref().is_some_and(|l| (l.roof, l.area) == (roof, area)) { self.now = None; }
        let lays = lays(f, tiles, roof);
        let laid: Vec<(i32, i32)> = tiles.iter().copied().filter(|t| lays.get(&f.room_at[id(*t)]).is_some_and(|l| l.has(t.0, t.1))).collect();
        if laid.is_empty() { return; }
        // No larger than what was laid there; and where it was before, if there is room for it.
        let least = laid.iter().fold((i32::MAX, i32::MAX), |a, t| (a.0.min(t.0), a.1.min(t.1)));
        let most = laid.iter().fold((0, 0), |a, t| (a.0.max(t.0 + 1), a.1.max(t.1 + 1)));
        let was = self.blocks.get(&(roof, area)).copied().filter(|b| least.0 >= b.from.0 && least.1 >= b.from.1 && most.0 <= b.from.0 + b.size.0 as i32 && most.1 <= b.from.1 + b.size.1 as i32);
        let size = ((most.0 - least.0) as usize, (most.1 - least.1) as usize);
        // Between two of them a cell stays free, that nobody sees out of one into the other.
        let scale = if self.compact > 1 || self.compact == 1 && roof { 2 } else { 1 };
        let Some(block) = was.or_else(|| self.give(size.0.div_ceil(scale) + 1, size.1.div_ceil(scale) + 1, false).map(|cell| Block { cell: cell + ACROSS + 1, from: least, size, scale })) else { return };
        self.blocks.insert((roof, area), block);
        for (x, y) in laid { self.of.insert((roof, x, y), block.address(x, y)); }
        self.todo.push((roof, area));
    }
    /// A wall: as long as it is straight, and as high as anything of it is, in whole tiles.
    fn stand(&mut self, f: &Floor, area: Area, tiles: &[(i32, i32)]) {
        self.todo.retain(|t| t.1 != area);
        if self.now.as_ref().is_some_and(|l| l.area == area) { self.now = None; }
        let k = (area.0 - WALLS) as usize;
        let id = |t: &(i32, i32)| (t.1 * f.w + t.0) as usize;
        let (low, high) = if f.is_land() {
            let (a, b) = [(-1, 0), (0, -1), (1, 0), (0, 1)][k];
            tiles.iter().fold((i32::MAX, i32::MIN), |(lo, hi), &(x, y)| {
                let p = f.walls.plots[id(&(x + a, y + b))];
                (lo.min((p.lo as i32).div_euclid(gem_core::bond::TILE)), hi.max(-(-(p.hi as i32)).div_euclid(gem_core::bond::TILE)))
            })
        } else {
            (tiles.iter().map(|t| f.ground[id(t)]).fold(f32::MAX, f32::min).floor() as i32,
                tiles.iter().map(|t| f.ceil[id(t)]).fold(f32::MIN, f32::max).ceil() as i32)
        };
        if high < UNDER || high > UNDER + UP_TO { return; }
        let along = |t: &(i32, i32)| if k % 2 == 0 { t.1 } else { t.0 };
        let (from, size) = ((along(&tiles[0]), high), (tiles.len(), (high - low).max(1) as usize));
        let was = self.blocks.get(&(false, area)).copied().filter(|b| b.from == from && b.size == size);
        let Some(block) = was.or_else(|| self.give(size.0 + 2, size.1 + 1, false).map(|cell| Block { cell: cell + ACROSS + 1, from, size, scale: 1 })) else { return };
        self.blocks.insert((false, area), block);
        for t in tiles { self.faces.insert((t.0, t.1, k), ((block.cell as i32 + along(t) - from.0) as u32, high)); }
        self.todo.push((false, area));
    }
    /// What hangs under the roof of an area. What is still there keeps its place.
    fn held(&mut self, f: &Floor, area: Area, tiles: &[(i32, i32)]) {
        let old: Vec<Hangs> = self.hangs.extract_if(.., |h| h.area == area).collect();
        let Some(lay) = tiles.iter().find_map(|t| f.laid(t.0, t.1, true)) else { return };
        let fresh = if lay.look() == Biome::Timber { TREES } else { 0 };
        let mut seen: HashSet<([i32; 2], [i32; 2])> = HashSet::new();
        // Wedge by wedge, those that go one way on one line are one rib.
        let mut ribs: BTreeMap<(u8, i32, i32, i32), Vec<(i32, i32)>> = BTreeMap::new();
        let mut all: Vec<Hangs> = vec![];
        let known = (area.0 == ROOM).then(|| self.beams.iter().find(|b| b.room == area.1 && !b.spars.is_empty())).flatten();
        if let Some(b) = known { for s in &b.spars { crate::joists::pieces(s, area, |id| 1 + id % TREES + fresh, &mut all); } }
        for (x, y) in tiles.iter().filter(|t| self.of.contains_key(&(true, t.0, t.1))) { for b in lay.beds(*x, *y) {
            if !b.beam || known.is_some() && b.cut != Cut::Boss || !seen.insert((b.from, b.to)) { continue; }
            match b.cut {
                Cut::Along(k) if b.of != Stuff::Wood => ribs.entry((k, b.from[1 - k as usize], b.to[1 - k as usize], b.up / 4)).or_default().push((b.from[k as usize], b.to[k as usize])),
                _ => all.push(Hangs { from: b.from, to: b.to, deep: b.up / 4, wood: None, tree: if b.of == Stuff::Wood { 1 + b.id % TREES + fresh } else { 0 }, area, way: (b.to[1] - b.from[1] > b.to[0] - b.from[0]) as usize, ends: [false; 2], burnt: None, fresh: false }),
            }
        } }
        for ((k, a, b, deep), mut runs) in ribs {
            runs.sort_unstable();
            let mut one = runs[0];
            let mut push = |r: (i32, i32)| { let (mut from, mut to) = ([a; 2], [b; 2]); (from[k as usize], to[k as usize]) = r; all.push(Hangs { from, to, deep, wood: None, tree: 0, area, way: k as usize, ends: [false; 2], burnt: None, fresh: false }); };
            // It goes on behind a boss.
            for r in runs.into_iter().skip(1) { if r.0 <= one.1 + TILE { one.1 = one.1.max(r.1); } else { push(std::mem::replace(&mut one, r)); } }
            push(one);
        }
        // What is on the page already, and is not to be looked at again with the whole roof.
        let waits = self.todo.contains(&(true, area)) || self.now.as_ref().is_some_and(|l| (l.roof, l.area) == (true, area));
        for mut h in all {
            if h.tree > 0 {
                let was = old.iter().find(|o| (o.from, o.to, o.deep) == (h.from, h.to, h.deep));
                h.wood = was.and_then(|o| o.wood);
                // Out of the same tree as before, however much of it is left.
                if let Some(o) = old.iter().find(|o| o.tree > 0 && o.way == h.way && (0..2).all(|k| o.from[k] <= h.from[k] && o.to[k] >= h.to[k])) { h.tree = o.tree; }
                let same = was.is_some_and(|o| (o.ends, o.burnt, o.fresh) == (h.ends, h.burnt, h.fresh));
                if h.wood.is_none() { h.wood = self.give(((h.to[h.way] - h.from[h.way]) as usize).div_ceil(N), 1, true).map(|c| c as u32); }
                let Some(first) = h.wood else { continue };
                if !waits && !same { self.timber(&h, first as usize); }
            }
            self.hangs.push(h);
        }
    }

    /// Looks at what is still to be looked at, the nearest first, until it was so many tiles or a little more, and says whether that was all.
    pub fn fill(&mut self, f: &Floor, eye: [f32; 2], tiles: usize) -> bool {
        let far = |a: &Area, b: &Block| {
            let off = |e: f32, from: i32, long: usize| (from as f32 - e).max(e - from as f32 - long as f32).max(0.);
            // A wall block lies flat on the page. Measure the distance to the run in the world.
            if a.0 >= WALLS {
                let along = (a.0 as usize + 1) % 2;
                let start = [a.1 as i32 % f.w, a.1 as i32 / f.w];
                return off(eye[along], start[along], b.size.0) + off(eye[1 - along], start[1 - along], 1);
            }
            off(eye[0], b.from.0, b.size.0) + off(eye[1], b.from.1, b.size.1)
        };
        // Out of doors one sees over everything.
        let walks = self.walks && !f.is_land();
        if walks { self.looks_about(f, eye); }
        let mut seen: HashSet<Area> = HashSet::new();
        if walks { for a in self.todo.iter().map(|t| t.1).chain(self.now.as_ref().map(|l| l.area)) { if !seen.contains(&a) && self.tiles[&a].iter().any(|t| self.sight[(t.1 * f.w + t.0) as usize]) { seen.insert(a); } } }
        // What is in sight may take all of a picture's time, and so may what holds that up.
        let much = |a: &Area, b: &Block, all: &[(bool, Area)]| if if walks { seen.contains(a) || all.iter().any(|t| seen.contains(&t.1)) } else { far(a, b) <= NEAR } { tiles } else { (tiles / FAR).max(1) };
        let mut n = 0;
        while n < tiles {
            if let Some(mut l) = self.now.take() {
                let most = much(&l.area, &l.block, &self.todo);
                if n < most { n += self.go_on(f, &mut l, most - n); }
                if l.rows == l.order.len() { self.done(&l); continue; }
                self.now = Some(l);
                break;
            }
            // A room that was laid goes before the country about it, for one stands in it.
            if self.todo.is_empty() {
                let Some((part, all)) = self.fields.fill(f, eye, &mut self.sides) else { break };
                self.sent(part);
                // A tile of the country has many more sorts of things in it than one of flags.
                n += all * WILD;
                continue;
            }
            // What is under one's feet goes before what is over one's head.
            let first = |t: &(bool, Area)| (walks && !seen.contains(&t.1), far(&t.1, &self.blocks[t]));
            let Some(k) = (0..self.todo.len()).filter(|k| { let (hid, far) = first(&self.todo[*k]); !hid || far <= BESIDE }).min_by(|a, b| { let (a, b) = (first(&self.todo[*a]), first(&self.todo[*b])); a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)) }.then(self.todo[*a].0.cmp(&self.todo[*b].0))) else { break };
            if n >= much(&self.todo[k].1, &self.blocks[&self.todo[k]], &[]) { break; }
            let (roof, area) = self.todo.swap_remove(k);
            self.now = self.look(f, roof, area, eye[1]);
        }
        let done = self.todo.is_empty() && self.now.is_none() && self.fields.done();
        self.bare = if walks { self.todo.iter().map(|t| t.1).chain(self.now.as_ref().map(|l| l.area)).any(|a| seen.contains(&a)) } else { !done };
        done
    }
    /// Notes which tiles one looks at from here and from a step to every side, as if every door stood open: so a room is there before its door is.
    fn looks_about(&mut self, f: &Floor, eye: [f32; 2]) {
        let own = (eye[0].floor() as i32, eye[1].floor() as i32);
        if self.stood == Some(own) { return; }
        self.stood = Some(own);
        self.sight.resize(f.tiles.len(), false);
        let clear = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h && { let i = (y * f.w + x) as usize; f.tiles[i].open() || f.flags[i] & gem_core::map::OPAQUE == 0 };
        for (a, b) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            if !clear(own.0 + a, own.1 + b) { continue; }
            let from = ((own.0 + a) as f32 + 0.5, (own.1 + b) as f32 + 0.5);
            for k in 0..WAYS {
                let (s, c) = (k as f32 * std::f32::consts::TAU / WAYS as f32).sin_cos();
                for step in 0..LOOKS * 2 {
                    let (x, y) = ((from.0 + c * step as f32 * 0.5).floor() as i32, (from.1 + s * step as f32 * 0.5).floor() as i32);
                    if !clear(x, y) { break; }
                    self.sight[(y * f.w + x) as usize] = true;
                }
            }
        }
        // A distant doorway can fall between two rays. For the areas the sweep missed,
        // one clear line to a tile is enough to get the whole area ready.
        if !f.inside(own.0, own.1) { return; }
        for area in self.todo.iter().map(|t| t.1).chain(self.now.as_ref().map(|l| l.area)) {
            let tiles = &self.tiles[&area];
            let at = |&(x, y): &(i32, i32)| (y * f.w + x) as usize;
            if tiles.iter().any(|t| self.sight[at(t)]) { continue; }
            if let Some(t) = tiles.iter().find(|&&(x, y)| gem_core::nav::clear(f, eye[0], eye[1], x as f32 + 0.5, y as f32 + 0.5, false)) {
                self.sight[at(t)] = true;
            }
        }
    }
    fn look(&self, f: &Floor, roof: bool, area: Area, eye: f32) -> Option<Look> {
        let (block, tiles) = (self.blocks[&(roof, area)], &self.tiles[&area]);
        if area.0 < WALLS && !tiles.iter().any(|t| f.laid(t.0, t.1, roof).is_some()) { return None; }
        let (w, h) = (block.size.0 * N, block.size.1 * N);
        // Where nobody laid any it is as deep as a joint, for the smaller copies take in what is beside them.
        let none = of(&Grain { high: -JOINT as i8, tone: 0, of: None }, roof, Biome::Stone);
        let mut left = vec![vec![]; block.size.1];
        for (x, y) in tiles {
            if area.0 >= WALLS { left[0].push((*x, *y)); continue; }
            let (a, b) = (x - block.from.0, y - block.from.1);
            if a >= 0 && b >= 0 && (a as usize) < block.size.0 && (b as usize) < block.size.1 { left[b as usize].push((*x, *y)); }
        }
        let mut order: Vec<usize> = (0..block.size.1).collect();
        order.sort_by(|a, b| { let off = |r: &usize| (block.from.1 as f32 + *r as f32 + 0.5 - eye).abs(); off(a).total_cmp(&off(b)) });
        Some(Look { roof, area, block, all: vec![none; w * h], high: vec![NONE; (w + 2 * ROUND) * (h + 2 * ROUND)], left, order, rows: 0, grains: 0, ways: HashMap::new(), open: f.is_land() })
    }
    /// Goes on with an area for as long as it takes to colour so many tiles, about, and says how long it took. Looking at two is as much work as colouring one.
    fn go_on(&mut self, f: &Floor, l: &mut Look, most: usize) -> usize {
        // A wall column includes all its courses. Charge it to the same budget as floor tiles.
        let mut n = 0;
        if l.area.0 >= WALLS && !l.left[0].is_empty() {
            let mut facing = f.facing().cracked(self.gives.iter().copied());
            let k = (l.area.0 - WALLS) as usize;
            while n < most && let Some((x, y)) = l.left[0].pop() {
                let a = l.left[0].len();
                let grains = facing.seen(x, y, k, l.block.from.1, l.block.size.1);
                Self::put_grains(l, a, 0, Biome::Stone, &grains);
                n += l.block.size.1;
            }
        }
        let lays: HashMap<i16, gem_core::paving::Lay> = if l.area.0 >= WALLS || l.left.iter().all(|r| r.is_empty()) { HashMap::new() }
            else { lays(f, &self.tiles[&l.area], l.roof).into_iter().map(|(r, k)| (r, match l.ways.remove(&r) { Some(w) => k.knowing(w), None => k })).collect() };
        while n < most && l.rows < l.order.len() {
            let r = l.order[l.rows];
            // A grain takes light from the next row too.
            let about = if l.open { 0..l.left.len() } else { r.saturating_sub(1)..(r + 2).min(l.left.len()) };
            if let Some(row) = about.into_iter().find(|k| !l.left[*k].is_empty()) {
                for _ in 0..2 { if let Some(t) = l.left[row].pop() { self.see(f, &lays, l, t); } }
                n += 1;
                continue;
            }
            if l.open { Self::carried_on(l); l.open = false; }
            self.draw(l, r * N + l.grains);
            n += (l.block.size.0 * STRIP / N).max(1);
            l.grains += STRIP;
            if l.grains == N { self.row_done(l, r); (l.rows, l.grains) = (l.rows + 1, 0); }
        }
        if l.left.iter().any(|r| !r.is_empty()) { l.ways = lays.iter().map(|(r, k)| (*r, k.ways().to_vec())).collect(); }
        n
    }
    fn see(&self, f: &Floor, lays: &HashMap<i16, gem_core::paving::Lay>, l: &mut Look, (x, y): (i32, i32)) {
        let (a, b) = ((x - l.block.from.0) as usize, (y - l.block.from.1) as usize);
        let Some(lay) = lays.get(&f.room_at[(y * f.w + x) as usize]) else { return };
        let grains = if l.roof && !self.parted.is_empty() { lay.seen_parted(x, y, &|x, y| self.parted.get(&((y * f.w + x) as usize)).map_or(0, |k| *k as i32)) } else { lay.seen(x, y) };
        Self::put_grains(l, a, b, lay.look(), &grains);
    }
    fn put_grains(l: &mut Look, a: usize, b: usize, look: Biome, grains: &[Grain]) {
        let w = l.block.size.0 * N;
        for (k, g) in grains.iter().enumerate() {
            let (u, v, g) = (a * N + k % N, b * N + k / N, of(g, l.roof, look));
            l.all[v * w + u] = g;
            l.high[(v + ROUND) * (w + 2 * ROUND) + u + ROUND] = g.high as i16;
        }
    }
    /// Out of doors nothing but earth ends it: what it is at its edge goes on a little below that.
    fn carried_on(l: &mut Look) {
        let (block, w) = (l.block, l.block.size.0 * N);
        let wide = w + 2 * ROUND;
        let had: Vec<bool> = (0..block.size.0 * block.size.1).map(|k| l.high[(k / block.size.0 * N + ROUND) * wide + k % block.size.0 * N + ROUND] != NONE).collect();
        let there = |a: i32, b: i32| a >= 0 && b >= 0 && a < block.size.0 as i32 && b < block.size.1 as i32 && had[b as usize * block.size.0 + a as usize];
        for b in 0..block.size.1 as i32 { for a in 0..block.size.0 as i32 {
            if there(a, b) { continue; }
            let Some((i, j)) = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().find(|d| there(a + d.0, b + d.1)) else { continue };
            let from = |d: i32, k: i32| match d { -1 => -1, 1 => N as i32, _ => k };
            for k in 0..(N * N) as i32 {
                let (u, v) = (k % N as i32, k / N as i32);
                let (s, t) = (a * N as i32 + from(i, u), b * N as i32 + from(j, v));
                l.all[(b * N as i32 + v) as usize * w + (a * N as i32 + u) as usize] = l.all[t as usize * w + s as usize];
            }
        } }
    }
    /// The next few rows of grains, in the light they lie in.
    fn draw(&mut self, l: &Look, from: usize) {
        let w = l.block.size.0 * N;
        let wide = w + 2 * ROUND;
        let (left, top) = (l.block.cell % ACROSS * N, l.block.cell / ACROSS * N);
        let ink = ink();
        let scale = l.block.scale;
        for v in (from..from + STRIP).step_by(scale) { for u in (0..w).step_by(scale) {
            // Keep a narrow opening or a split even if it is only one grain wide.
            let (du, dv) = if scale == 1 { (0, 0) } else {
                [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().min_by_key(|&(a, b)| l.all[(v + b) * w + u + a].high).unwrap()
            };
            let (u, v) = (u + du, v + dv);
            let g = l.all[v * w + u];
            let (at, own) = ((v + ROUND) * wide + u + ROUND, g.high as i32);
            // How much higher another is. Up is north on a floor and on a roof. What is not there changes nothing.
            let off = |k: usize| { let h = l.high[k]; if h == NONE { 0 } else { h as i32 - own } };
            let (west, east, south, north) = (off(at - 1), off(at + 1), off(at + wide), off(at - wide));
            let sunk: i32 = [west, east, south, north, off(at + 3 * wide - 3), off(at + 3 * wide + 3), off(at - 3 * wide - 3), off(at - 3 * wide + 3), off(at - 5 * wide)].iter().map(|d| (*d).clamp(-4, 24)).sum();
            let steep = |a: i32, b: i32| a.clamp(-STEEP, STEEP) - b.clamp(-STEEP, STEEP) + 2 * STEEP;
            let lean = ink.leans[(steep(south, north) * (4 * STEEP + 1) + steep(west, east)) as usize];
            let (rgb, to) = (ink.shades.rgb(g.kind as usize, g.tone, g.high, sunk), (top + v / scale) * WIDE + left + u / scale);
            // A joint in a wall loses light as mortar drops out, in proportion to its depth.
            let rgb = if l.area.0 >= WALLS && g.kind == 6 && own <= -(gem_core::tuning::facing::MORTAR + gem_core::tuning::facing::EMPTY) {
                let less = (1. + own as f32 * 0.25 * 0.14).max(0.1);
                rgb.map(|c| (c as f32 * less) as u8)
            } else { rgb };
            self.sides[0][to] = [rgb[0], rgb[1], rgb[2], 255];
            self.sides[1][to] = [lean[0], lean[1], (own + LEVEL as i32).clamp(0, 255) as u8, 0];
        } }
    }
    /// Past its edge a page goes on as it is there: at both ends of a row, and above the first and under the last.
    fn row_done(&mut self, l: &Look, r: usize) {
        let n = N / l.block.scale;
        let (w, h) = (l.block.size.0 * n, l.block.size.1 * n);
        let (left, top) = (l.block.cell % ACROSS * N, l.block.cell / ACROSS * N);
        let past = if l.area.0 >= WALLS { N } else { SPARE };
        let (mut from, mut to) = (top + r * n, top + (r + 1) * n);
        for s in &mut self.sides {
            for v in from..to { let row = v * WIDE + left; let (a, b) = (s[row], s[row + w - 1]); s[row - past..row].fill(a); s[row + w..row + w + past].fill(b); }
            for (at, edge) in [(r == 0, top), (r + 1 == l.block.size.1, top + h - 1)] { if at { for k in 0..SPARE {
                let to = if edge == top { top - 1 - k } else { top + h + k };
                s.copy_within(edge * WIDE + left - past..edge * WIDE + left + w + past, to * WIDE + left - past);
            } } }
        }
        if r == 0 { from -= SPARE; }
        if r + 1 == l.block.size.1 { to += SPARE; }
        // Even a half-cell row is sent on the boundary of the smallest mip.
        from -= from % SPARE;
        self.sent(Part { at: (left - past, from), size: (w.next_multiple_of(SPARE) + 2 * past, to.next_multiple_of(SPARE) - from) });
    }
    fn done(&mut self, l: &Look) {
        if l.roof { for h in self.hangs.clone().into_iter().filter(|h| h.area == l.area) { if let Some(first) = h.wood { self.timber(&h, first as usize); } } }
    }
    fn sent(&mut self, p: Part) { self.fresh.push(p); if !self.all.contains(&p) { self.all.push(p); } }
    fn timber(&mut self, b: &Hangs, first: usize) {
        let (from, long) = (b.from[b.way], b.to[b.way] - b.from[b.way]);
        let (left, top) = (first % ACROSS * N, first / ACROSS * N);
        let stock = log(b.broad(), b.deep, b.tree - 1);
        for (k, g) in stock.iter().enumerate() {
            // It goes round after so many grains, and lies there from where it does in the world.
            let (v, u) = (k / lay::ROUND as usize, (k as i32 % lay::ROUND - from).rem_euclid(lay::ROUND));
            for u in (u..long).step_by(lay::ROUND as usize) { self.put((left + u as usize, top + v), &crate::joists::charred(&if b.fresh { crate::joists::hewn(g) } else { *g }, b.burnt, from + u)); }
        }
        // A cut face spans the width even on a splinter shorter than it is broad.
        if b.ends != [false; 2] {
            let at = if b.ends[0] { from } else { from + long - 1 };
            let grain = |row: i32| &stock[(row * lay::ROUND + at.rem_euclid(lay::ROUND)) as usize];
            for v in 0..b.deep { for u in 0..b.broad() {
                let face = crate::joists::heart(grain(v), grain(b.deep + u));
                self.put((left + u as usize, top + (2 * b.deep + b.broad() + v) as usize), &crate::joists::charred(&face, b.burnt, at));
            } }
        }
        self.sent(Part { at: (left, top), size: ((long.max(b.broad()) as usize).next_multiple_of(SPARE), N) });
    }
}
/// Every room, and every piece of passage whose tiles lie side by side and go one way; the tiles of each row by row.
fn areas(f: &Floor) -> Vec<(Area, Vec<(i32, i32)>)> {
    let mut rooms: BTreeMap<Area, Vec<(i32, i32)>> = BTreeMap::new();
    if f.is_land() {
        rooms.extend(yards(f));
    } else {
        let way: Vec<Option<(bool, Biome)>> = (0..f.tiles.len()).map(|i| f.passage(i as i32 % f.w, i as i32 / f.w)).collect();
        let mut had = vec![false; f.tiles.len()];
        for i in 0..f.tiles.len() {
            let t = (i as i32 % f.w, i as i32 / f.w);
            if let Ok(r) = usize::try_from(f.room_at[i]) { rooms.entry((ROOM, r)).or_default().push(t); continue; }
            if way[i].is_none() || had[i] { continue; }
            had[i] = true;
            let mut all = vec![t];
            let mut k = 0;
            while k < all.len() {
                let (x, y) = all[k];
                for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    if a < 0 || b < 0 || a >= f.w || b >= f.h { continue; }
                    let j = (b * f.w + a) as usize;
                    if !had[j] && way[j] == way[i] { had[j] = true; all.push((a, b)); }
                }
                k += 1;
            }
            all.sort_unstable_by_key(|t| (t.1, t.0));
            rooms.insert((PASSAGE, i), all);
        }
    }
    let broken = |x: i32, y: i32| f.tiles[(y * f.w + x) as usize].open() && f.walls.at(x, y).is_some();
    // Walls, side by side as far as they go straight on. What a blow takes out of one is not drawn, and the rest of it is as it was.
    // One sees no such wall out of a tile that was broken open: there it is raw.
    for k in 0..4 {
        let whole = |x: i32, y: i32| { let (a, b) = [(-1, 0), (0, -1), (1, 0), (0, 1)][k]; f.walled(x, y, k) && [(x, y), (x + a, y + b)].iter().all(|t| !broken(t.0, t.1)) };
        let (lines, long) = if k % 2 == 0 { (f.w, f.h) } else { (f.h, f.w) };
        for l in 0..lines {
            let mut run: Vec<(i32, i32)> = vec![];
            for p in 0..=long {
                let t = if k % 2 == 0 { (l, p) } else { (p, l) };
                if p < long && run.len() + 3 < ACROSS && whole(t.0, t.1) { run.push(t); continue; }
                if let Some(first) = run.first() { rooms.insert((WALLS + k as u8, (first.1 * f.w + first.0) as usize), std::mem::take(&mut run)); }
                if p < long && whole(t.0, t.1) { run.push(t); }
            }
        }
    }
    rooms.into_iter().collect()
}
/// Who laid the tiles of an area, by whose room each is.
fn lays<'a>(f: &'a Floor, tiles: &[(i32, i32)], roof: bool) -> HashMap<i16, gem_core::paving::Lay<'a>> {
    let mut out = HashMap::new();
    for t in tiles {
        let room = f.room_at[(t.1 * f.w + t.0) as usize];
        if !out.contains_key(&room) { if let Some(l) = f.laid(t.0, t.1, roof) { out.insert(room, l); } }
    }
    out
}
/// The same out of doors: whatever somebody laid in one way that hangs together, with nothing of the ground about it. The boards of a shed
/// are no part of the yard before it: as one they would be too tall for the page of a small card.
fn yards(f: &Floor) -> Vec<(Area, Vec<(i32, i32)>)> {
    let laid = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h && { let i = (y * f.w + x) as usize; f.tiles[i].open() && f.soil.get(i) == Some(&gem_core::land::Soil::Built) };
    let way = |x: i32, y: i32| usize::try_from(f.room_at[(y * f.w + x) as usize]).ok().and_then(|r| f.rooms.get(r)).map(|r| r.biome);
    let (mut had, mut out) = (vec![false; f.tiles.len()], vec![]);
    for i in 0..f.tiles.len() {
        let t = (i as i32 % f.w, i as i32 / f.w);
        if had[i] || !laid(t.0, t.1) { continue; }
        had[i] = true;
        let (mut all, mut k) = (vec![t], 0);
        while k < all.len() {
            let (x, y) = all[k];
            for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let j = (b * f.w + a) as usize;
                if laid(a, b) && !had[j] && way(a, b) == way(t.0, t.1) { had[j] = true; all.push((a, b)); }
            }
            k += 1;
        }
        all.sort_unstable_by_key(|t| (t.1, t.0));
        out.push(((PASSAGE, i), all));
    }
    out
}
/// Of how many trees all beams were cut. The same once more is for carpenters' rooms, where they are not black with smoke.
const TREES: u32 = 8;
/// How much darker boards overhead are than those one walks on.
const OVERHEAD: f32 = 0.6;
/// A beam out of one of them, `lay::ROUND` grains long, each of its three faces by itself: a side, what is under it, and the other side, which goes on to the end of the cell.
pub(crate) fn log(broad: i32, deep: i32, tree: u32) -> std::sync::Arc<Vec<Laid>> {
    static ALL: std::sync::Mutex<Vec<((i32, i32, u32), std::sync::Arc<Vec<Laid>>)>> = std::sync::Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = all.iter().find(|l| l.0 == (broad, deep, tree)) { return l.1.clone(); }
    let mut out = vec![];
    for (n, (wide, rows)) in [(deep, deep), (broad, broad), (deep, TILE - deep - broad)].into_iter().enumerate() {
        let half = wide as f32 / 2.;
        let face: Vec<Lies> = (0..wide * lay::ROUND).map(|k| {
            let g = lay::beam(k % lay::ROUND, (k / lay::ROUND) as f32 + 0.5 - half, half, (tree % TREES) as i32 * 3 + n as i32);
            if tree < TREES { g } else { Lies { of: Of::Wood, tone: g.tone - OVERHEAD, ..g } }
        }).collect();
        let at = |u: i32, v: i32| face[(v.clamp(0, wide - 1) * lay::ROUND + u.rem_euclid(lay::ROUND)) as usize];
        for v in 0..rows { let v = v.min(wide - 1); for u in 0..lay::ROUND { out.push(lay::seen(at(u, v), |i, j| at(u + i, v - j).high)); } }
    }
    let l = std::sync::Arc::new(out);
    all.push(((broad, deep, tree), l.clone()));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;
    use gem_core::map::Options;

    /// A floor as a world sets it up, with the masons' plans in it.
    fn floor(seed: u32, depth: u32) -> Floor { let mut f = Floor::generate(seed, depth, Options::default()); f.walls.plots = gem_core::bond::plots(&f); f }

    /// Each paving tile owns its part of the small page. Splitting one roof changes
    /// its own grains, not those of any other room that fits in the same texture.
    #[test]
    fn small_pages_keep_their_own_roof_damage() {
        let f = Floor::generate(1, 2, Options::default());
        let mut small = Pages::default();
        let mut tall = Pages { most: TALL, ..Default::default() };
        for p in [&mut small, &mut tall] { p.follow(&f, true); }
        assert!(small.compact > 0 && tall.compact == 0);
        let mut occupied = HashSet::new();
        for &(roof, x, y) in small.of.keys() {
            let c = small.at(roof, x, y).unwrap();
            let (u, v) = c.corner();
            let side = if c.quarter == 0 { N } else { N / 2 };
            assert!(u + side <= ACROSS * N && v + side <= MOST * N);
            for b in (v..v + side).step_by(N / 2) { for a in (u..u + side).step_by(N / 2) {
                assert!(occupied.insert((a, b)), "tile {x},{y} reuses {a},{b}");
            } }
        }
        let (&area, tiles) = small.tiles.iter().filter(|(a, _)| a.0 == ROOM && small.blocks.contains_key(&(true, **a))).max_by_key(|(a, t)| (t.len(), **a)).unwrap();
        let split: BTreeMap<_, _> = tiles.iter().map(|&(x, y)| ((y * f.w + x) as usize, 4)).collect();
        let mut before = BTreeMap::new();
        let mut changed = 0;
        for after in [false, true] {
            for p in [&mut small, &mut tall] {
                if after { p.parts(split.clone()); p.follow(&f, false); }
                assert!(p.fill(&f, [0.; 2], usize::MAX));
                assert!(p.fresh.iter().all(|r| [r.at.0, r.at.1, r.size.0, r.size.1].iter().all(|n| n % SPARE == 0)));
            }
            for &(roof, x, y) in tall.of.keys().filter(|k| k.0) {
                let (u, v) = small.at(roof, x, y).unwrap().corner();
                let (a, b) = tall.at(roof, x, y).unwrap().corner();
                let mut signature = 0;
                for j in 0..N / 2 { for i in 0..N / 2 {
                    let at = (v + j) * WIDE + u + i;
                    let original = (b + j * 2) * WIDE + a + i * 2;
                    let expected = [0, WIDE, 1, WIDE + 1].map(|d| tall.sides[1][original + d][2]).into_iter().min().unwrap();
                    assert_eq!(small.sides[1][at][2], expected, "roof {x},{y} at {i},{j}");
                    signature = page_key(signature, expected as u32);
                } }
                if after && before[&(x, y)] != signature {
                    assert_eq!(f.room_at[(y * f.w + x) as usize], area.1 as i16);
                    changed += 1;
                }
                before.insert((x, y), signature);
            }
        }
        assert!(changed > 0, "no crack reached the page");
    }
    #[test]
    fn the_shader_finds_a_cell_where_it_was_put() {
        let s = include_str!("shaders/level.wgsl");
        // One goes down into a joint by quarters of a grain, as heights are, or a level top is passed by a little and drawn as the side of a stone.
        assert!(s.contains("const SUNK: f32 = 4.0;") && s.contains("deep += SUNK / 16.0;"));
        assert!(s.contains(&format!("const ACROSS: u32 = {ACROSS}u;")) && s.contains(&format!("(m.meta_.x & {PAGED}u) != 0u")));
        // Whatever the code is, a float has room for all of it.
        assert!(((ACROSS * TALL) as u32 * 64) < 1 << 24);
    }
    /// A long wall is spread over pictures. It looks the same when laid in one.
    #[test]
    fn a_wall_laid_a_column_at_a_time_keeps_every_stone() {
        let f = floor(26, 3);
        let mut p = Pages { most: TALL, ..Default::default() };
        p.follow(&f, true);
        let area = p.todo.iter().filter(|t| t.1.0 >= WALLS).max_by_key(|t| p.tiles[&t.1].len()).unwrap().1;
        let mut slow = p.look(&f, false, area, 0.).unwrap();
        assert!(slow.left[0].len() > 1);
        p.go_on(&f, &mut slow, 1);
        assert_eq!(slow.left[0].len(), slow.block.size.0 - 1);
        while slow.rows < slow.order.len() { p.go_on(&f, &mut slow, 1); }
        let mut fast = p.look(&f, false, area, 0.).unwrap();
        p.go_on(&f, &mut fast, usize::MAX);
        assert_eq!(slow.high, fast.high);
        assert!(slow.high.iter().any(|h| *h > 0));
    }
    #[test]
    fn cracking_one_wall_leaves_the_floor_and_roof_alone() {
        let f = floor(26, 3);
        let mut p = Pages { most: TALL, ..Default::default() };
        p.follow(&f, true);
        let area = p.todo.iter().filter(|t| t.1.0 >= WALLS).max_by_key(|t| p.tiles[&t.1].len()).unwrap().1;
        let (x, y) = p.tiles[&area][0];
        let (dx, dy) = gem_core::building::SIDES[(area.0 - WALLS) as usize];
        let weak = gem_core::building::Weak { x: x - dx, y: y - dy, room: 0, ground: 0., left: 0. };
        let was = p.told();
        p.todo.clear();
        p.cracks_are(&[weak]);
        assert_ne!(was, p.told());
        p.follow(&f, false);
        assert!(p.todo.contains(&(false, area)) && p.todo.iter().all(|t| t.1.0 >= WALLS));
        p.cracks_are(&[]);
        assert_eq!(was, p.told());
    }
    /// A room is looked at again when anything in it changes, and then it is as if it had been looked at for the first time.
    #[test]
    fn a_page_that_is_kept_up_is_as_a_new_one() {
        let mut f = floor(26, 3);
        let mut kept = Level::default();
        kept.build(&f);
        let (x, y) = (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))).find(|p| (-1..=1).all(|b| (-1..=1).all(|a| kept.pages.at(false, p.0 + a, p.1 + b).is_some()))).unwrap();
        let eye = [x as f32, y as f32];
        kept.pages.fill(&f, eye, usize::MAX);
        kept.pages.fresh.clear();
        let i = (y * f.w + x) as usize;
        f.ground[i] -= 0.5;
        kept.pages.follow(&f, false);
        assert!(kept.pages.fill(&f, eye, usize::MAX));
        assert!(kept.pages.fresh.contains(&kept.pages.all[0]) || kept.pages.fresh.len() < kept.pages.all.len());
        let mut new = Pages::default();
        new.follow(&f, true);
        // The first thing on the card is the row somebody stands in, and no more than a picture has the time for, however large the room.
        while new.fresh.is_empty() { new.fill(&f, [x as f32 + 0.5, y as f32 + 0.5], 1); }
        let (row, own) = (new.fresh[0], new.at(false, x, y).unwrap().cell as usize / ACROSS * N);
        assert!(row.at.1 <= own && row.at.1 + row.size.1 >= own + N && row.size.1 <= N + 2 * SPARE);
        assert!(new.now.as_ref().is_some_and(|l| l.left.len() < 4 || l.left.iter().any(|r| !r.is_empty())));
        // A little at a time comes to the same.
        while !new.fill(&f, [0.; 2], 1) {}
        let cell = |p: &Pages, k: usize, c: Cell| -> Vec<[u8; 4]> { let c = c.cell as usize; (0..N * N).map(|i| p.sides[k][(c / ACROSS * N + i / N) * WIDE + c % ACROSS * N + i % N]).collect() };
        for y in 0..f.h { for x in 0..f.w { for roof in [false, true] {
            let (a, b) = (kept.pages.at(roof, x, y), new.at(roof, x, y));
            assert_eq!(a.is_some(), b.is_some(), "{roof} {x} {y}");
            if let (Some(a), Some(b)) = (a, b) { for k in 0..2 { assert!(cell(&kept.pages, k, a) == cell(&new, k, b), "{roof} {x} {y}"); } }
        } } }
    }
    /// Whoever walks about finds all laid that he can look at, and what he cannot is not worked at before he comes near.
    #[test]
    fn what_is_in_sight_is_laid_and_what_is_far_waits() {
        let f = Floor::generate(26, 3, Options::default());
        let mut p = Pages { most: TALL, walks: true, ..Default::default() };
        p.follow(&f, true);
        let all = p.todo.len();
        for r in &f.rooms {
            let eye = [r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.];
            if !f.tiles[f.idx(eye[0], eye[1])].open() { continue; }
            for _ in 0..1000 { p.fill(&f, eye, 64); }
            for y in 0..f.h { for x in 0..f.w { if gem_core::nav::clear(&f, eye[0], eye[1], x as f32 + 0.5, y as f32 + 0.5, false) { assert!(p.laid(false, x, y) && p.laid(true, x, y), "{x} {y} from {eye:?}"); } } }
            if r.id == 0 { assert!(p.todo.len() * 2 > all, "{} of {all} wait", p.todo.len()); }
        }
    }
    /// Joints that open and close again leave the page as it was, and only the roof they are in is looked at again.
    #[test]
    fn a_roof_that_parts_is_looked_at_again_and_nothing_else() {
        let f = Floor::generate(26, 3, Options::default());
        let mut p = Pages::default();
        p.follow(&f, true);
        while !p.fill(&f, [0.; 2], usize::MAX) {}
        let (was, told) = (p.sides.clone(), p.told());
        p.fresh.clear();
        let i = (0..f.tiles.len()).find(|i| p.at(true, *i as i32 % f.w, *i as i32 / f.w).is_some()).unwrap();
        p.parts([(i, 3)].into());
        assert!(p.told() != told);
        p.follow(&f, false);
        assert_eq!(p.todo.len(), 1);
        while !p.fill(&f, [0.; 2], usize::MAX) {}
        assert!(p.sides != was);
        p.parts(Default::default());
        p.follow(&f, false);
        while !p.fill(&f, [0.; 2], usize::MAX) {}
        assert!(p.sides == was && p.told() == told);
    }

    #[test]
    fn a_pick_repaints_only_the_chipped_paving_face() {
        use gem_core::tuning::EYE_H;
        let mut w = gem_core::World::lab_on(Floor::generate(0, 1, Options::default()));
        let (x, y) = (41.5, 13.125);
        let from = (x - 0.44, y);
        w.lab_stand(from.0, from.1);
        w.lab_pick();
        let mut p = Pages::default();
        p.follow(&w.floor, true);
        while !p.fill(&w.floor, [x, y], usize::MAX) {}
        let was = p.sides.clone();
        w.lab_strikes(from, (x, y), -((EYE_H - 0.1) / 0.44_f32).atan(), false);
        assert!(w.floor.paving_cuts().any(|(i, roof, _)| i == w.floor.idx(x, y) && !roof));
        p.follow(&w.floor, false);
        assert!(!p.todo.is_empty() && p.todo.iter().all(|&(roof, _)| !roof));
        while !p.fill(&w.floor, [x, y], usize::MAX) {}
        assert!(p.sides != was);
    }
    /// What the shader takes for a gap is one: deeper than any joint, and no deeper than where slabs have parted.
    #[test]
    fn a_gap_is_deeper_than_any_joint() {
        let s = include_str!("shaders/level.wgsl");
        let from = s.find("const PARTED: f32 = ").unwrap() + 20;
        let gap: f32 = s[from..from + 3].parse().unwrap();
        assert!(gap * 4. > JOINT as f32 && gap * 4. < -OPEN.high as f32);
    }
    /// The page has room for every floor, and no picture waits long for a room.
    #[test]
    fn every_floor_has_room_on_the_page() {
        let (mut most, mut low, mut of) = (0, 0, 0);
        let seeds = gem_asked::seeds(60).filter(|k| *k != 2);
        for (seed, depth) in [(518, 3), (26, 3), (7, 1), (11, 2), (40, 3), (3, 2), (102, 3)].into_iter().chain(seeds.map(|k| (100 + k, k % 3 + 1))) {
            let f = floor(seed, depth);
            let mut p = Pages { most: TALL, ..Default::default() };
            let from = std::time::Instant::now();
            p.most = TALL;
            p.follow(&f, true);
            let laid = from.elapsed();
            let (mut n, mut longest) = (0, 0.);
            loop { let from = std::time::Instant::now(); let done = p.fill(&f, [f.w as f32 / 2., f.h as f32 / 2.], 64); n += 1; longest = from.elapsed().as_secs_f32().max(longest); if done { break; } }
            println!("floor {depth} of {seed}: {} rows, {} things hang, {:.1} ms to settle, {n} pictures, the longest {:.1} ms", p.rows(), p.hangs.len(), laid.as_secs_f32() * 1000., longest * 1000.);
            assert!(!p.full, "seed {seed} depth {depth}: no room on the page");
            (most, low, of) = (most.max(p.rows()), low + (p.rows() <= MOST) as i32, of + 1);
        }
        println!("{most} of {TALL} rows at the most, and {low} of {of} floors fit on {MOST}");
    }
}
