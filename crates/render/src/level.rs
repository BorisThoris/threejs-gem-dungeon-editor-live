//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use bytemuck::{Pod, Zeroable};
use gem_core::heights::{RISER, Steps};
use gem_core::land::{SKY, Soil};
use gem_core::map::{DOOR_H, DoorKind, Floor, ROUND, ThingKind, Tile};

/// One rectangle for `level.wgsl` and `land.wgsl`. `pos[3]` is the height of the ground its wall stands on.
///
/// Who has which bits, so that no two mean different things by one. Ask team skin11 before you take a new one.
/// * `meta[0]`: the kind in `& 15`; 16 its foot stands in water; 32 its layer chars, by the bank; 64 so does its second layer. 128 is free.
/// * `meta[1]`, wild slabs apart: the layer in `& 15`: 0..=5 the looks, and `CEILINGS` more for ceilings. In `>> 4` the layer it runs into at a border, to be looked at only where `ends` is not nought.
/// * `meta[2]`: which neighbours stand higher.
/// * `meta[3]`: 0 for most. Of ceilings, 1..=96 how much is asked of the roof, for the lens, 100..=103 a crack that opens, 110 one that has closed, and 120 where it is broken. Over 127 it is drawn by `fs_land` (`program`). 253 rock of
///   a cave (caves8, not in yet), 126 a raw face, where a block is out of a wall (`masonry`): built, so under 128. 128..=238 is wild ground, and `meta[1]` and the rest of
///   this byte say which soils meet there: there are 7, so it gets no higher. 239..=252 are free.
/// * `pos[3]` of open country underfoot (kind 0, wild): how rich the soil is, 0 to 1 (soil18, not in yet). Of a wall of the yard: the yard's own level (soil18, not in yet).
/// * `lift`: how much higher each corner is, in 512ths, first the two with the smaller y (on a wall: its top), of each two first the one further west (on a wall: north or west). An odd one is of a corner that may slip.
/// * Locations of an instance: 0 `pos`, 1 `size`, 2 `meta`, 3 `lift`, 4 and 5 `lean`, 6 and 7 `nudge`, 8 `ends`. Between the stages: 0 `at`,
///   1 `uv`, 2 `meta`, 3 `size`, 4 `base`, 5 `lean`, 6 `real`, 7 `ends`.
/// * `lean` of a built wall, which has no slope: how far a band's top lies below the wall's top (east), and its foot above the wall's foot
///   (south), for the dark in the corners (shape18, not in yet).
#[derive(Clone, Copy, Pod, Zeroable, Default)]
#[repr(C)]
pub struct Slab { pub(crate) pos: [f32; 4], pub(crate) size: [f32; 2], /// Kind, layer, what is beside it, and whether it was inside until somebody broke it.
    pub(crate) meta: [u8; 4], pub(crate) lift: [i16; 4], pub(crate) lean: [[i8; 4]; 2], /// How far it is from the first of its two layers to the second at each corner of its tile, west before east and north before south, also where it is only a part of one.
    pub(crate) ends: [u8; 4] }
/// Both layers of a face in the one byte, the first in the low half. Open country packs that byte in its own way.
pub(crate) fn both(two: (gem_core::map::Biome, gem_core::map::Biome), from: u8) -> u8 { (from + two.0 as u8) | (from + two.1 as u8) << 4 }

/// Which program draws a slab: what somebody built, below as above, or open country and its water. They are sent and drawn in this order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Program { Built, Land }
impl Program { pub const ALL: [Program; 2] = [Program::Built, Program::Land]; }
impl Slab {
    pub fn program(&self) -> Program { if self.meta[3] > 127 { Program::Land } else { Program::Built } }
}

const FINE: f32 = 256.;
/// How steep the cones are that hold the land (`cones`).
const CONE: f32 = 0.5;
/// Heights that slopes are drawn between lie on 256ths, so that one corner is one point for whoever draws to it.
fn snap(h: f32) -> f32 { (h * FINE).round() / FINE }
fn lifts(from: f32, to: [f32; 4]) -> [i16; 4] { to.map(|h| ((h - from) * FINE).round().clamp(-32000., 32000.) as i16) }
/// Which way the ground faces at each corner of a tile, from the corners on both sides.
fn leans(f: &Floor, x: i32, y: i32) -> [[i8; 4]; 2] {
    let own = f.corners(x, y);
    let at = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
    // Over an edge the ground is another one, and has no say in how this lies.
    let near = |k: usize, a: i32, b: i32| { let h = f.corner(a, b); if (h - own[k]).abs() < 0.8 { h } else { own[k] } };
    let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
    let fall = |dx: i32, dy: i32| std::array::from_fn(|k| byte((near(k, at[k].0 - dx, at[k].1 - dy) - near(k, at[k].0 + dx, at[k].1 + dy)) / 2.));
    [fall(1, 0), fall(0, 1)]
}
/// Whether the corner north-west of a tile is one of wild rock, with nothing built or roofed at it.
fn slips(f: &Floor, x: i32, y: i32) -> bool {
    let at = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
    at.iter().all(|&(a, b)| a >= 0 && b >= 0 && a < f.w && b < f.h && { let i = (b * f.w + a) as usize; f.tiles[i] != Tile::Void && f.soil.get(i).is_some_and(|s| *s != Soil::Built) && (!f.tiles[i].open() || f.ceil[i] >= SKY) })
        && at.iter().any(|&(a, b)| !f.tiles[(b * f.w + a) as usize].open())
}
/// The top of what is solid, or of what grew over a roof, at its corners. Rock runs from tile to tile and is worn down where it ends;
/// what somebody built is as level as they left it.
fn crown(f: &Floor, x: i32, y: i32) -> [f32; 4] {
    let i = (y * f.w + x) as usize;
    let grown = |i: usize| (f.soil[i] != Soil::Built).then(|| if !f.tiles[i].open() { f.ceil[i] } else if f.ceil[i] < SKY { f.over[i] } else { f32::MIN }).filter(|h| f.tiles[i] != Tile::Void || *h > 0.);
    let Some(own) = grown(i) else { return [snap(if f.tiles[i].open() { f.over[i] } else { f.ceil[i] }); 4] };
    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| {
        let (mut sum, mut n, mut low, mut lip) = (0., 0., f32::MAX, false);
        for (a, b) in [(a - 1, b - 1), (a, b - 1), (a - 1, b), (a, b)] {
            if a < 0 || b < 0 || a >= f.w || b >= f.h { continue; }
            let i = (b * f.w + a) as usize;
            lip |= f.is_land() && gem_core::country::on_shelf(a, b);
            match grown(i) { Some(h) if h > f32::MIN => (sum, n) = (sum + h, n + 1.), Some(_) => low = low.min(f.ground[i]), None => {} }
        }
        let h = if n > 0. { sum / n } else { own };
        snap(if low < h && !lip { h - ((h - low) * 0.35).min(1.1) } else { h })
    })
}
/// Which way a tile faces that is a face of its own.
fn facet(c: [f32; 4]) -> [[i8; 4]; 2] {
    let byte = |v: f32| (v / 1.5 * 127.).round().clamp(-127., 127.) as i8;
    [[byte((c[0] + c[2] - c[1] - c[3]) / 2.); 4], [byte((c[0] + c[1] - c[2] - c[3]) / 2.); 4]]
}
/// The face between two tiles whose corners do not meet, seen from the first, on its side `k`: from where to where, and its lifts. It
/// goes no higher than the first one's roof.
fn riser(own: [f32; 4], next: [f32; 4], k: usize, roof: f32) -> Option<(f32, f32, [i16; 4])> {
    let (low, high) = (EDGES[k].0.map(|c| own[c]), EDGES[k].1.map(|c| next[c].min(roof)));
    let high = [high[0].max(low[0]), high[1].max(low[1])];
    if high[0] < low[0] + 0.005 && high[1] < low[1] + 0.005 { return None; }
    let (from, to) = (low[0].min(low[1]), high[0].max(high[1]));
    let (a, b) = (lifts(to, [high[0], high[1], 0., 0.]), lifts(from, [low[0], low[1], 0., 0.]));
    Some((from, to, [a[0], a[1], b[0], b[1]]))
}
/// On each side of a tile (west, north, east, south): its own corners there, and those of the next that meet them.
const EDGES: [([usize; 2], [usize; 2]); 4] = [([0, 2], [1, 3]), ([0, 1], [2, 3]), ([1, 3], [0, 2]), ([2, 3], [0, 1])];

/// Side of the tile map texture; every floor fits.
pub const MAP: usize = 128;
/// How far water lies below the ground around it.
pub use gem_core::land::SUNK;

pub(crate) const FLOOR: u8 = 0;
pub(crate) const CEILING: u8 = 1;
pub(crate) const WALL: u8 = 2; // + 0 facing east, 1 south, 2 west, 3 north
const WATER: u8 = 6;
/// With the kind in `meta[0]`: its layer is of what chars, and so burns to black scales. So far floors have it, walls not yet.
const CHARS: u8 = 32;
fn chars(two: (gem_core::map::Biome, gem_core::map::Biome)) -> u8 { let k = |b| if gem_core::tread::laid(b).0.looks().chars { CHARS } else { 0 }; k(two.0) | k(two.1) << 1 }
/// The array layer ceilings start at.
pub const CEILINGS: u8 = 6;

#[derive(Default)]
pub struct Level {
    key: (u32, u32, i32, usize, u32, u32), pub slabs: Vec<Slab>,
    /// r: solid, or up to 115 how thick smoke hangs there, g: height of round furniture over its ground / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0. Where heights are written wide: g on solid tiles that they are rough, b whether an open one slopes (128) and
    /// has the sky over it (64) and then the foot of its cone, else its ceiling, a the top of what is there, as `clear_of` in common.wgsl has it.
    pub texels: Vec<[u8; 4]>,
    /// Heights with room, for floors that need it, else empty: two rows' halves of `MAP` each, as `high` in common.wgsl reads them.
    pub highs: Vec<[u8; 4]>, /// How high anything on such a floor stands.
    pub top: f32,
    pub biomes: Vec<u8>, pub ground: Vec<f32>, treads: Vec<u8>, /// Decks: over which tile, and how high.
    pub decks: Vec<(u32, f32)>, pub w: i32, pub h: i32, /// The corners of tiles that slope, if any do.
    corners: Vec<[f32; 4]>,
    /// What is to be seen of the roof, by tile: `BROKEN` where it has come down, `SCAR` where it cracked and held,
    /// `CRACKS` and up to 3 more where it is on its way, or how much is asked of it, 1 to `MOST`.
    pub over: Vec<u8>,
    flags: Vec<u8>, open: u32, /// How far on the run was when last seen.
    time: f32,
}

/// A cracked wall nobody has broken is a wall in every way that can be seen.
pub fn solid(f: &Floor, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= f.w || y >= f.h { return true; }
    let i = (y * f.w + x) as usize;
    !f.tiles[i].open() || f.door_at[i] >= 0 && { let d = &f.doors[f.door_at[i] as usize]; d.kind == DoorKind::Crack && d.open == 0. }
}

/// All under 128, which on the card is soil. In `over`: the roof over a tile is down. And the most that a lens may say of one that is not.
pub const BROKEN: u8 = 120;
pub const MOST: u8 = 96;
/// A crack that opens, in four steps, and one that has closed.
pub const CRACKS: u8 = 100;
pub const SCAR: u8 = 110;
/// From 128 on that byte says what soil it is, on the card as well.
const _: () = assert!(BROKEN < 128 && MOST < CRACKS && CRACKS + 3 < SCAR && SCAR < BROKEN);
/// What is left of the beams over a hole: they stick out of whatever edge of it still holds, each broken off where it would.
fn stubs(to: &mut Vec<Slab>, f: &Floor, x: i32, y: i32, holds: impl Fn(i32, i32) -> bool) {
    const HALF: f32 = 0.07;
    const DEEP: f32 = 0.16;
    for (dx, dy) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
        if !holds(x + dx, y + dy) { continue; }
        let i = f.idx(x as f32 + 0.5, y as f32 + 0.5);
        let g = f.ground[i];
        // The edge it sticks out of is a neighbour's ceiling, or this one's as it was.
        let top = f.ceil[i] - 0.22;
        for k in 0..2 {
            let whim = |n: u32| ((i as u32 * 8 + k * 4 + n + (dx + 2 * dy + 2) as u32 * 131).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.;
            if whim(0) < 0.3 { continue; }
            let (long, at) = (0.12 + 0.36 * whim(1), 0.25 + 0.5 * k as f32 + 0.16 * (whim(2) - 0.5));
            let (a, b) = if dx + dy < 0 { (0., long) } else { (1. - long, 1.) };
            let (lo, hi) = if dx != 0 { ([a, at - HALF], [b, at + HALF]) } else { ([at - HALF, a], [at + HALF, b]) };
            let (lo, hi) = ([x as f32 + lo[0], y as f32 + lo[1]], [x as f32 + hi[0], y as f32 + hi[1]]);
            let of = gem_core::map::Biome::Timber as u8;
            to.push(Slab { pos: [lo[0], lo[1], top - DEEP, top - DEEP], size: [hi[0] - lo[0], hi[1] - lo[1]], meta: [CEILING, CEILINGS + of, 0, 0], ..Default::default() });
            for (side, at, wide) in [(0, [hi[0], lo[1]], hi[1] - lo[1]), (1, [lo[0], hi[1]], hi[0] - lo[0]), (2, lo, hi[1] - lo[1]), (3, lo, hi[0] - lo[0])] {
                to.push(Slab { pos: [at[0], at[1], top - DEEP, g], size: [wide, DEEP], meta: [WALL + side, of, 0, 0], ..Default::default() });
            }
        }
    }
}

impl Level {
    /// Whether a floor has heights that eight bits have no room for: see `highs`.
    pub fn wide(f: &Floor) -> bool { !f.soil.is_empty() || (0..f.tiles.len()).any(|i| f.tiles[i].open() && (f.ground[i] < -2. || f.ceil[i] > 8.)) }
    /// "Same seed" goes from one run into the next on the very same floor. Its clock starts again, and only that tells them
    /// apart: whatever was drawn on the floor or on what stands there was the last run's. Before `build`.
    pub fn at(&mut self, time: f32) {
        if time < self.time { self.key = Default::default(); }
        self.time = time;
    }
    /// Rebuilds when the floor under us is another one (first), or a wall has come down (second).
    pub fn build(&mut self, f: &Floor) -> (bool, bool) {
        let key = (f.seed, f.depth, f.w * 1000 + f.h, f.opened.len() + 1000 * f.things.iter().filter(|t| gem_core::shards::pier(f, t).is_some()).count(),
            self.over.iter().enumerate().fold(0u32, |a, (i, k)| if *k == 0 { a } else { a.wrapping_mul(0x0100_0193) ^ (i as u32) << 8 ^ *k as u32 }), f.walls.rev);
        if key == self.key { return (false, false); }
        let new = (key.0, key.1, key.2) != (self.key.0, self.key.1, self.key.2);
        self.key = key;
        (self.w, self.h) = (f.w, f.h);
        self.flags.clear(); // so the tile map follows
        self.texels.clear();
        self.texels.resize(MAP * MAP, [255, 0, 0, 0]);
        self.ground.clone_from(&f.ground);
        self.treads.clone_from(&f.treads);
        self.decks.clear();
        self.decks.extend((0..f.decks.len()).map(|k| (f.decks[k].tile, f.deck_faces(k).1)));
        self.corners.clear();
        if !f.soil.is_empty() { self.corners.extend((0..f.tiles.len() as i32).map(|i| if f.slopes(i as usize) { f.corners(i % f.w, i / f.w).map(snap) } else { [f.ground[i as usize]; 4] })); }
        // Eight bits have room for so much, and most floors need no more.
        let wide = Level::wide(f);
        self.highs.clear();
        self.highs.resize(if wide { 2 * MAP * MAP } else { 0 }, [0; 4]);
        self.top = (0..f.tiles.len()).fold(0f32, |t, i| t.max(if !f.tiles[i].open() { f.ceil[i] } else { f.ground[i].max(f.over.get(i).copied().unwrap_or(0.)) }));
        self.biomes.clear();
        self.biomes.extend((0..f.tiles.len()).map(|i| f.built_at(i) as u8));

        self.slabs.clear();
        if f.is_land() { self.build_land(f); self.build_rubble_top(f); self.stone_decks(f); self.loosen(f); self.slabs.sort_by_key(Slab::program); return (new, true); }
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // Where the ground, or the water, can be seen to be.
        let ground = |x: i32, y: i32| f.ground[id(x, y)] - if f.tiles[id(x, y)] == Tile::Water { SUNK } else { 0. };
        let lie = |x: i32, y: i32| if f.slopes(id(x, y)) { self.corners[id(x, y)] } else { [ground(x, y); 4] };
        let ceil = |x: i32, y: i32| f.ceil[id(x, y)];
        let over = |x: i32, y: i32| self.over.get(id(x, y)).copied().unwrap_or(0);
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // Walls that are not whole any more draw themselves.
        let bitten = |x: i32, y: i32| !f.walls.of.is_empty() && f.walls.at(x, y).is_some();
        for w in &f.walls.of { crate::masonry::blocks(f, w, self.biomes[id(w.x, w.y)], &mut self.slabs); }
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let (fx, fy, g, c) = (x as f32, y as f32, ground(x, y), ceil(x, y));
            let (two, mix) = f.border(id(x, y));
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            let steps = f.steps_in(id(x, y));
            if let Some(s) = steps { Self::flight(&mut self.slabs, s, (fx, fy), g, two, mix); }
            else { self.slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR | chars(two) }, both(two, 0), low, 0], ends: mix, ..if f.slopes(id(x, y)) { Slab { lift: lifts(g, lie(x, y)), lean: leans(f, x, y), ..Default::default() } } else { Default::default() } }); }
            if !bitten(x, y) { self.slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, both(two, CEILINGS), mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), over(x, y)], ends: mix, ..Default::default() }); }
            if over(x, y) == BROKEN && !bitten(x, y) { stubs(&mut self.slabs, f, x, y, |a, b| solid(f, a, b) || over(a, b) != BROKEN); }
            // The faces of whatever stands around, seen from here: whole walls, risers, and the drop of a lower ceiling.
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                let own = lie(x, y);
                let slabs = &mut self.slabs;
                // Along the wall, the same above as below.
                let (p, q) = [(0, 2), (0, 1), (1, 3), (2, 3)][k];
                let ends = [mix[p], mix[q], mix[p], mix[q]];
                let mut face = |from: f32, to: f32, turns: u8, lift: [i16; 4]| if to > from + 0.005 {
                    slabs.push(Slab { pos: [at[0], at[1], from, f.ground[id(x, y)]], size: [1., to - from], meta: [WALL + k as u8, both(two, 0), turns, 0], lift, ends, ..Default::default() });
                };
                let beside = if solid(f, a, b) { None } else { f.steps_in(id(a, b)) };
                if steps.is_some() || beside.is_some() {
                    // Along a flight the ground is as high as each step is, and so is the wall beside it.
                    let n = steps.map_or(0, |s| s.n).max(beside.map_or(0, |s| s.n));
                    for k2 in 0..n {
                        let along = (k2 as f32 + 0.5) / n as f32;
                        let rim = |out: bool| { let e = if (dx + dy > 0) != out { 0.999 } else { 0. }; if dx != 0 { (e, along) } else { (along, e) } };
                        let (u, v) = rim(false);
                        let from = gem_core::heights::rises(g, steps, u, v);
                        let to = if solid(f, a, b) { if bitten(a, b) { continue; } c } else { let (u, v) = rim(true); gem_core::heights::rises(ground(a, b), beside, u, v).min(c) };
                        if to <= from + 0.005 { continue; }
                        let (sx, sy) = (dy.abs() as f32, dx.abs() as f32);
                        let off = k2 as f32 / n as f32;
                        slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32 + sx * off, fy + (dy > 0) as u8 as f32 + sy * off, from, from], size: [1. / n as f32, to - from], meta: [WALL + k as u8, both(two, 0), if solid(f, a, b) { 12 } else { 8 }, 0], ends, ..Default::default() });
                    }
                    if !solid(f, a, b) && ceil(a, b) < c { slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32, ceil(a, b).max(g), g], size: [1., c - ceil(a, b).max(g)], meta: [WALL + k as u8, both(two, 0), 4, 0], ends, ..Default::default() }); }
                    continue;
                }
                let foot = |from: f32| { let l = lifts(from, own); [0, 0, l[EDGES[k].0[0]], l[EDGES[k].0[1]]] };
                if bitten(x, y) || bitten(a, b) {
                    if !solid(f, a, b) { face(g, ground(a, b).min(c), 8, [0; 4]); }
                } else if solid(f, a, b) {
                    // Along the wall: are the next tiles over walls that turn a corner here?
                    let (sx, sy) = (dy.abs(), dx.abs());
                    face(g, c, solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1 | 4 | 8, foot(g));
                } else {
                    if f.slopes(id(x, y)) || f.slopes(id(a, b)) { if let Some((from, to, lift)) = riser(own, lie(a, b), k, c) { face(from, to, 8, lift); } } else { face(g, ground(a, b).min(c), 8, [0; 4]); }
                    face(ceil(a, b).max(g), c, 4, [0; 4]);
                }
            }
        } }
        self.stone_decks(f);
        // What the roof stands on its pillars with.
        for t in &f.things { if let Some((from, to)) = gem_core::shards::pier(f, t) {
            const HALF: f32 = 0.25;
            let (g, biome) = (f.ground_at(t.x, t.y), self.biomes[f.idx(t.x, t.y)]);
            for (k, (dx, dy)) in [(HALF, -HALF), (-HALF, HALF), (-HALF, -HALF), (-HALF, -HALF)].into_iter().enumerate() {
                self.slabs.push(Slab { pos: [t.x + dx, t.y + dy, g + from, g], size: [HALF * 2., to - from], meta: [WALL + k as u8, biome, 4, 0], ..Default::default() });
            }
        } }
        if !f.soil.is_empty() { self.loosen(f); }
        (new, true)
    }

    /// The steps of a flight that lie in one tile: the top of each, and the riser up to it from the one before.
    fn flight(to: &mut Vec<Slab>, s: Steps, (x, y): (f32, f32), middle: f32, two: (gem_core::map::Biome, gem_core::map::Biome), mix: [u8; 4]) {
        let deep = 1. / s.n as f32;
        let along = s.up < 2;
        for k in 0..s.n {
            let h = middle + (k as f32 + 1. - s.n as f32 * 0.5) * RISER;
            // Which strip of the tile, counted from its west or north side.
            let j = if s.up % 2 == 0 { k } else { s.n - 1 - k } as f32;
            let (at, size) = if along { ([x + j * deep, y], [deep, 1.]) } else { ([x, y + j * deep], [1., deep]) };
            // Its back lies in the corner of the next.
            let back = [2u8, 1, 8, 4][s.up as usize];
            to.push(Slab { pos: [at[0], at[1], h, h], size, meta: [FLOOR | chars(two), both(two, 0), back, 0], ends: mix, ..Default::default() });
            if k == 0 { continue; }
            // Seen from below, looking the way the flight climbs: the same faces walls have.
            let face = [2u8, 0, 3, 1][s.up as usize];
            let edge = if s.up % 2 == 0 { j * deep } else { (j + 1.) * deep };
            let from = if along { [x + edge, y] } else { [x, y + edge] };
            // What it is there of the way across the tile, as the shader counts from corner to corner of all of it.
            let at = |p: usize, q: usize| (mix[p] as f32 + (mix[q] as f32 - mix[p] as f32) * edge).round() as u8;
            let (a, b) = if along { (at(0, 1), at(2, 3)) } else { (at(0, 2), at(1, 3)) };
            let ends = [a, b, a, b];
            to.push(Slab { pos: [from[0], from[1], h - RISER, h - RISER], size: [1., RISER], meta: [WALL + face, both(two, 0), 8, 0], ends, ..Default::default() });
        }
    }

    /// Marks the corners that may slip: the last bit of a lift.
    fn loosen(&mut self, f: &Floor) {
        for s in &mut self.slabs { for k in 0..4 {
            let (a, b) = match s.meta[0] & 15 { FLOOR | CEILING | WATER => (k & 1, k >> 1), w if (w - WALL) % 2 == 0 => (0, k & 1), _ => (k & 1, 0) };
            // Blocks out of a broken wall are half a tile wide and have no corner of a tile's to slip.
            s.lift[k] = s.lift[k] * 2 + (s.size[0] >= 1. && slips(f, s.pos[0] as i32 + a as i32, s.pos[1] as i32 + b as i32)) as i16;
        } }
    }

    /// Decks of stone: a top, an underside, and a side wherever the next tile has none as high. Planks are bodies, and what rides
    /// on a raft is drawn by whoever moves it.
    fn stone_decks(&mut self, f: &Floor) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        for (k, d) in f.decks.iter().enumerate().filter(|(_, d)| d.raft == 0 && d.stuff != gem_matter::Stuff::Wood) {
            let (x, y, biome) = (d.tile as i32 % f.w, d.tile as i32 / f.w, self.biomes[d.tile as usize]);
            let (fx, fy, (under, top)) = (x as f32, y as f32, f.deck_faces(k));
            self.slabs.push(Slab { pos: [fx, fy, top, top], size: [1., 1.], meta: [FLOOR, biome, 0, 0], ..Default::default() });
            self.slabs.push(Slab { pos: [fx, fy, under, under], size: [1., 1.], meta: [CEILING, CEILINGS + biome, 0, 0], ..Default::default() });
            // Its own sides look outward: the faces a wall has that stands on the other side of them.
            for (face, (a, b), at) in [(0, (1, 0), [fx + 1., fy]), (1, (0, 1), [fx, fy + 1.]), (2, (-1, 0), [fx, fy]), (3, (0, -1), [fx, fy])] {
                let j = id(x + a, y + b);
                if solid(f, x + a, y + b) || f.ground[j] >= top - 0.01 || f.deck_over(j).is_some_and(|q| (f.deck_faces(q).1 - top).abs() < 0.01) { continue; }
                self.slabs.push(Slab { pos: [at[0], at[1], under, under], size: [1., top - under], meta: [WALL + face, biome, 0, 0], ..Default::default() });
            }
        }
    }
    /// A land with a sky. Every tile is a pile of what is solid and what is air, and wherever the air of one stands beside the
    /// solid of the next there is a face to see: so roofs have an outside, and hills a top.
    fn build_land(&mut self, f: &Floor) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h;
        let sea = |x: i32, y: i32| !on(x, y) || f.tiles[id(x, y)] == Tile::Void;
        let foot = |i: usize| snap(f.ground[i] - if f.tiles[i] == Tile::Water { SUNK } else { 0. });
        // The corners of the ground of a tile, as it is drawn.
        let lie = |x: i32, y: i32| { let i = id(x, y); if solid(f, x, y) { crown(f, x, y) } else if f.slopes(i) { self.corners[i] } else { [foot(i); 4] } };
        // The air over a tile, from where to where; under a roof there is some below it too.
        let air = |x: i32, y: i32| -> [(f32, f32); 2] {
            if sea(x, y) { return [(gem_core::land::SEA - 1., SKY), (0., 0.)]; }
            let i = id(x, y);
            if solid(f, x, y) { [(f.ceil[i], SKY), (0., 0.)] } else if f.ceil[i] < SKY { [(foot(i), f.ceil[i]), (f.over[i], SKY)] } else { [(foot(i), SKY), (0., 0.)] }
        };
        let soil = |x: i32, y: i32| if sea(x, y) { Soil::Shore } else { f.soil[id(x, y)] };
        const SIDES: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        for y in 0..f.h { for x in 0..f.w {
            if sea(x, y) { continue; }
            let (i, fx, fy, biome) = (id(x, y), x as f32, y as f32, self.biomes[id(x, y)]);
            // Which sorts of ground meet here, for their edges to run into each other: three bits for its own and each neighbour's.
            let own = soil(x, y) as u8;
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(a, b)| match soil(x + a, y + b) { Soil::Built => own, s => s as u8 });
            let (packed, spare) = if own == 0 { (biome, 0) } else { (near[0] | near[1] << 3 | (near[2] & 3) << 6, own | (near[2] >> 2) << 3 | near[3] << 4) };
            let here = air(x, y);
            for (k, (lo, hi)) in here.into_iter().enumerate().filter(|(_, a)| a.1 > a.0) {
                // What stands well over this ground darkens its edge; a hillside is not a stair.
                let over = |x: i32, y: i32, z: f32| !sea(x, y) && air(x, y).iter().all(|a| a.0 > z + 0.6 || a.1 < z + 0.3);
                let low = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (over(x + d.0, y + d.1, lo) as u8) << k);
                let wet = f.tiles[i] == Tile::Water;
                let hem = if k == 0 { lie(x, y) } else { crown(f, x, y) };
                let grown = k == 1 || solid(f, x, y);
                let sloped = grown || f.slopes(i);
                // Turf on what somebody built.
                let turf = (k == 1 || solid(f, x, y)) && f.turfed(x, y);
                let (packed, spare, own) = if turf { let s = Soil::Meadow as u8; (s | s << 3 | (s & 3) << 6, s | s << 4, s) } else { (packed, spare, own) };
                self.slabs.push(Slab { pos: [fx, fy, lo, if own != 0 && !wet { f.rich(x, y) } else { lo }], size: [1., 1.], meta: [if wet && k == 0 { WATER } else { FLOOR | if own == 0 && !wet { let b = f.built_at(i); chars((b, b)) } else { 0 } }, if wet { 3 } else { packed }, if wet { ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | ((!sea(x + d.0, y + d.1) && f.tiles[id(x + d.0, y + d.1)] != Tile::Water) as u8) << k) } else { low }, spare | (128 * (if wet { k == 0 } else { own != 0 }) as u8)], ..if sloped { Slab { lift: lifts(lo, hem), lean: if grown { facet(hem) } else { leans(f, x, y) }, ..Default::default() } } else { Default::default() } });
                if hi < SKY {
                    let lower = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (solid(f, x + d.0, y + d.1) as u8) << k);
                    self.slabs.push(Slab { pos: [fx, fy, hi, hi], size: [1., 1.], meta: [CEILING, if own == 0 { CEILINGS + biome } else { own | own << 3 | (own & 3) << 6 }, lower, if own == 0 { 0 } else { 128 | own | (own >> 2) << 3 | own << 4 }] , ..Default::default() });
                }
                for (s, (dx, dy)) in SIDES.into_iter().enumerate() {
                    let (a, b) = (x + dx, y + dy);
                    if sea(a, b) { continue; }
                    let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                    // What is solid in the next tile: below its air, and between its two airs.
                    let there = air(a, b);
                    let roof = there[1].1 > there[1].0;
                    let rock = soil(a, b) as u8;
                    for (from, foot) in [(lo - 9., true), (there[0].1, false)].into_iter().take(1 + roof as usize) {
                        let (from, to, lift) = if foot {
                            let Some((from, to, lift)) = riser(hem, lie(a, b), s, hi) else { continue };
                            (from, to, lift)
                        } else {
                            // Between a roof and what grows on it.
                            let Some((_, top, lift)) = riser([from.max(lo); 4], crown(f, a, b), s, hi) else { continue };
                            (from.max(lo), top, lift)
                        };
                        if to <= from + 0.005 { continue; }
                        let (sx, sy) = (dy.abs(), dx.abs());
                        let turn = |x: i32, y: i32| over(x, y, lo) as u8;
                        let ends = if to - from < 0.35 { 0 } else { turn(x - sx, y - sy) | turn(x + sx, y + sy) << 1 | (foot as u8) << 3 | ((hi < SKY) as u8) << 2 };
                        self.slabs.push(Slab { pos: [at[0], at[1], from, if let Some(first) = f.courses(a, b) { first } else if rock == 0 { f.ground[id(a, b)].max(lo.min(f.ground[i])) } else { lo }], size: [1., to - from], meta: [WALL + s as u8, if rock == 0 { self.biomes[id(a, b)] } else { rock | rock << 3 | (rock & 3) << 6 }, ends, if rock == 0 { 0 } else { 128 | rock | (rock >> 2) << 3 | rock << 4 }] , lift, ..Default::default() });
                    }
                }
            }
        } }
    }

    /// The stones that lie on the yard's wall, each a small pile on the top of its tile.
    fn build_rubble_top(&mut self, f: &Floor) {
        const N: i32 = gem_core::earth::STONES as i32;
        const S: f32 = 1. / N as f32;
        // How high it is at a stone's place, by stones counted from the corner of the land; beside the wall there is nothing.
        let high = |i: i32, j: i32| { let (x, y) = (i.div_euclid(N), j.div_euclid(N)); f.rubble_top(x, y).map_or(f32::MIN, |r| f.ceil[(y * f.w + x) as usize] + r[j.rem_euclid(N) as usize][i.rem_euclid(N) as usize]) };
        for y in 0..f.h { for x in 0..f.w {
            let (Some(stones), Some(first)) = (f.rubble_top(x, y), f.courses(x, y)) else { continue };
            let (c, biome) = (f.ceil[(y * f.w + x) as usize], self.biomes[(y * f.w + x) as usize]);
            for j in 0..N { for i in 0..N {
                let h = stones[j as usize][i as usize];
                if h <= 0. { continue; }
                let (a, b, top) = (x * N + i, y * N + j, c + h);
                let (fx, fy) = (a as f32 * S, b as f32 * S);
                let over = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].iter().enumerate().fold(0u8, |m, (k, d)| m | ((high(a + d.0, b + d.1) > top + 0.12) as u8) << k);
                self.slabs.push(Slab { pos: [fx, fy, top, top], size: [S, S], meta: [FLOOR, biome, over, 0], ..Default::default() });
                for (k, (dx, dy)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
                    let from = high(a + dx, b + dy).max(c);
                    if top > from + 0.005 { self.slabs.push(Slab { pos: [fx + (dx > 0) as u8 as f32 * S, fy + (dy > 0) as u8 as f32 * S, from, first], size: [S, top - from], meta: [WALL + k as u8, biome, 0, 0], ..Default::default() }); }
                }
            } }
        } }
    }

    /// Follows doors and furniture. Returns whether the texture has to be sent again.
    pub fn update(&mut self, f: &Floor) -> bool {
        // Doors rise between flag changes, so their progress counts too.
        let open = f.doors.iter().fold(0u32, |a, d| a.wrapping_mul(31).wrapping_add((d.open * 255.) as u32)).wrapping_add(f.walls.rev.wrapping_mul(0x9e37_79b1));
        if self.flags == f.flags && open == self.open { return false; }
        self.flags.clone_from(&f.flags);
        self.open = open;
        let wide = !self.highs.is_empty();
        let two = |a: f32, b: f32| { let [a, b] = [a, b].map(|h| (((h + 64.) * FINE).round().clamp(0., 65535.) as u16).to_be_bytes()); [a[0], a[1], b[0], b[1]] };
        let eighth = |h: f32| (h / 8. * 255.).round().clamp(0., 255.) as u8;
        let top = |h: f32| ((h + 2.) * 8.).ceil().clamp(0., 255.) as u8;
        let lid = |h: f32| if h > 90. { 64 } else { ((h + 2.) * 2.).floor().clamp(0., 63.) as u8 };
        for y in 0..f.h.min(MAP as i32) { for x in 0..f.w.min(MAP as i32) {
            let i = (y * f.w + x) as usize;
            self.texels[y as usize * MAP + x as usize] = if solid(f, x, y) { [255, 0, 0, 0] }
                else if wide { [0, 0, f.slopes(i) as u8 * 128 + lid(f.ceil[i]), 0] } else { [0, 0, eighth(f.ceil[i]), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] };
            if wide {
                let k = y as usize * 2 * MAP + x as usize;
                let rough = solid(f, x, y) && f.soil.get(i).is_some_and(|s| *s != Soil::Built);
                if rough { self.texels[y as usize * MAP + x as usize][1] = 255; }
                let over = if rough { crown(f, x, y).iter().sum::<f32>() / 4. } else if solid(f, x, y) { f.ceil[i] } else { f.over.get(i).copied().unwrap_or(f.ceil[i]) };
                self.highs[k] = two(f.ground[i], f.ceil[i]);
                self.highs[k + MAP] = two(over, snap(f.corner(x, y)));
                self.texels[y as usize * MAP + x as usize][3] = top(if solid(f, x, y) { over } else { f.ground[i] - 0.4 });
            }
        } }
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            for (x, y) in d.tiles() {
                let g = f.ground[(y * f.w + x) as usize];
                if wide {
                    self.highs[y as usize * 2 * MAP + x as usize] = two(g, g + d.open * DOOR_H);
                    self.texels[y as usize * MAP + x as usize][2] = lid(g + d.open * DOOR_H);
                } else { self.texels[y as usize * MAP + x as usize][2] = eighth(g + d.open * DOOR_H); }
            }
        }
        for t in f.things.iter().filter(|t| !t.gone && gem_core::elder::is_elder(t.kind)) { for i in f.elder_covers(t) {
            if f.flags[i] & ROUND == 0 { continue; }
            let texel = &mut self.texels[(i / f.w as usize) * MAP + i % f.w as usize];
            texel[1] = 255;
            if wide { texel[3] = texel[3].max(top(f.ground[i] + 8.)); }
        } }
        // A hole in a wall is an opening over a sill.
        for w in &f.walls.of {
            let i = (w.y * f.w + w.x) as usize;
            if let Some((from, to)) = w.hole().filter(|_| !f.tiles[i].open() && f.flags[i] & gem_core::map::OPAQUE == 0) {
                let at = w.y as usize * MAP + w.x as usize;
                if wide {
                    self.highs[w.y as usize * 2 * MAP + w.x as usize] = two(from, to);
                    self.texels[at] = [0, 0, lid(to), top(from)];
                } else { self.texels[at] = [0, eighth(from), eighth(to), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8]; }
            }
        }
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if f.flags[i] & ROUND == 0 { continue; }
            let h = match t.kind { k if gem_core::green::is_tree(k) => 5., ThingKind::Pillar => 8., ThingKind::Statue | ThingKind::Forge => 2., ThingKind::Cask | ThingKind::Barrel | ThingKind::Crate | ThingKind::Well => 1., _ => continue };
            let texel = &mut self.texels[(t.y as usize) * MAP + t.x as usize];
            texel[1] = eighth(h).max(1);
            if wide { texel[3] = texel[3].max(top(f.ground[i] + h)); }
        }
        if !f.soil.is_empty() { self.cones(); }
        true
    }

    /// How high the foot of a cone stands on each tile under the sky, so that nothing round about is out of it: `sunlit` in sky.wgsl.
    fn cones(&mut self) {
        let mut all: Vec<f32> = (0..MAP * MAP).map(|i| match self.texels[i] {
            [_, _, _, 255] => 64.,
            [r, _, b, _] if r < 128 && b & 64 == 0 => { let h = self.highs[i / MAP * 2 * MAP + i % MAP + MAP]; u16::from_be_bytes([h[0], h[1]]) as f32 / FINE - 64. }
            [_, _, _, a] => a as f32 / 8. - 2.,
        }).collect();
        // There and back again, each from the four it has passed. Such a way is up to a twelfth longer than the straight one.
        use std::f32::consts::SQRT_2;
        let step = CONE * 0.92;
        for back in [false, true] { for n in 0..MAP * MAP {
            let (i, s) = if back { (MAP * MAP - 1 - n, -1) } else { (n, 1) };
            let (x, y) = ((i % MAP) as i32, (i / MAP) as i32);
            for (dx, dy, far) in [(-1, 0, 1.), (0, -1, 1.), (-1, -1, SQRT_2), (1, -1, SQRT_2)] {
                let (x, y) = (x + dx * s, y + dy * s);
                if x >= 0 && y >= 0 && x < MAP as i32 && y < MAP as i32 { all[i] = all[i].max(all[y as usize * MAP + x as usize] - far * step); }
            }
        } }
        // From side to side of two tiles it is up to a tile's diagonal less.
        for (t, h) in self.texels.iter_mut().zip(&all) { if t[0] < 128 && t[2] & 64 != 0 { t[2] = t[2] & 0xc0 | ((h + CONE * 1.42 + 2.) * 2.).ceil().clamp(0., 63.) as u8; } }
    }

    pub fn ground_at(&self, x: f32, y: f32) -> f32 {
        let (u, v) = (x - x.floor(), y - y.floor());
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return 0. }
        let i = (y * self.w + x) as usize;
        if let Some(c) = self.corners.get(i) { return gem_core::land::rise(*c, u, v); }
        gem_core::heights::rises(self.ground[i], self.treads.get(i).and_then(|b| Steps::read(*b)), u, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stands_out_of_a_cone() {
        let f = Floor::land(gem_core::land::LAND);
        let mut l = Level::default();
        l.build(&f);
        l.update(&f);
        let tall: Vec<(f32, f32, f32)> = (0..MAP * MAP).filter(|i| l.texels[*i][3] > 0).map(|i| ((i % MAP) as f32, (i / MAP) as f32, l.texels[i][3] as f32 / 8. - 2.)).collect();
        for i in (0..MAP * MAP).step_by(7).filter(|i| l.texels[*i][0] < 128 && l.texels[*i][2] & 64 != 0) {
            let (x, y, foot) = ((i % MAP) as f32, (i / MAP) as f32, (l.texels[i][2] & 63) as f32 / 2. - 2.);
            for (a, b, top) in &tall {
                let far = (((a - x).abs() - 1.).max(0.)).hypot(((b - y).abs() - 1.).max(0.));
                assert!(foot + CONE * far >= top - 0.01, "{x} {y} by {a} {b}: {foot}, {top} at {far}");
            }
        }
    }
    /// What is built and what grew are drawn by two programs, each a run of its own in what is sent.
    #[test]
    fn every_slab_lies_with_those_of_its_program() {
        let of = |f: &Floor| { let mut l = Level::default(); l.build(f); l.slabs.iter().map(|s| (s.program(), s.meta[0])).collect::<Vec<_>>() };
        let land = of(&Floor::land(gem_core::land::LAND));
        assert!(land.is_sorted_by_key(|s| s.0));
        for k in Program::ALL { assert!(land.iter().any(|s| s.0 == k), "the land has none for {k:?}"); }
        assert!(land.iter().all(|s| s.1 != WATER || s.0 == Program::Land), "its water has a shore");
        assert!(of(&gem_core::World::lab(5).floor).iter().all(|s| s.0 == Program::Built));
    }
    /// Rays go through a tile on one look when `free_of` in common.wgsl says so, so that may never let them through anything.
    #[test]
    fn one_look_never_misses_what_is_in_the_way() {
        for f in [Floor::land(gem_core::land::LAND), gem_core::World::lab(5).floor] {
            let mut l = Level::default();
            l.build(&f);
            l.update(&f);
            if l.highs.is_empty() { continue; }
            let height = |t: [u8; 4], k: usize| u16::from_be_bytes([t[k], t[k + 1]]) as f32 / FINE - 64.;
            for y in 0..f.h as usize { for x in 0..f.w as usize {
                let (t, k) = (l.texels[y * MAP + x], y * 2 * MAP + x);
                let (ground, ceil, over, solid) = (height(l.highs[k], 0), height(l.highs[k], 2), height(l.highs[k + MAP], 0), t[0] > 127);
                let most = if solid { over } else if t[1] > 0 { ground + t[1] as f32 * 8. / 255. } else { ground - 0.45 };
                let top = t[3] as f32 / 8. - 2.;
                assert!(t[3] == 255 || top >= most - 0.02, "{x} {y}: {top} for {most}");
                assert!(t[3] == 0 || top < most + 0.2, "and is near: {x} {y}: {top} for {most}");
                if solid { continue; }
                assert_eq!(t[2] & 64 != 0, ceil > 90., "{x} {y}");
                if ceil < 90. { assert!((t[2] & 63) as f32 / 2. - 2. <= ceil.max(-2.), "{x} {y}: {ceil}"); }
            } }
        }
    }

    /// What a floor is laid with is said beside its kind, and only where it is of what chars.
    #[test]
    fn only_floors_that_char_burn_to_scales() {
        let (mut chars, mut sooty) = (0, 0);
        for (seed, depth) in (1..4).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| (s, d))) {
            let f = Floor::generate(seed, depth, Default::default());
            let mut l = Level::default();
            l.build(&f);
            for s in l.slabs.iter().filter(|s| s.meta[0] & 15 == FLOOR && s.meta[3] == 0) {
                let two = f.border(f.idx(s.pos[0] + s.size[0] * 0.5, s.pos[1] + s.size[1] * 0.5)).0;
                let [is, next] = [two.0, two.1].map(|b| gem_core::tread::laid(b).0.looks().chars);
                assert_eq!((s.meta[0] & CHARS != 0, s.meta[0] & CHARS << 1 != 0), (is, next), "{:?}", s.meta);
                if is { chars += 1 } else { sooty += 1 }
            }
        }
        assert!(chars > 0 && sooty > 0, "{chars} {sooty}");
    }
}
