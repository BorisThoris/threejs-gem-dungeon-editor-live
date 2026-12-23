//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use bytemuck::{Pod, Zeroable};
use gem_core::land::{SKY, Soil};
use gem_core::map::{DOOR_H, DoorKind, Floor, ROUND, ThingKind, Tile};
use gem_core::tread::{faced, laid};

/// One rectangle for `level.wgsl`. `pos[3]` is the height of the ground its wall stands on.
///
/// Who has which bits, so that no two mean different things by one. Ask team skin11 before you take a new one.
/// * `meta[0]`: the kind in `& 15`; 16 its foot stands in water; 32 its layer is of wood; 64 so is its second layer. 128 is free.
/// * `meta[1]`, wild slabs apart: the layer in `& 15`: 0..=5 the looks, and `CEILINGS` more for ceilings. In `>> 4` the layer it runs into at a border (biome6, not in yet), to be looked at only where `ends` is not nought.
/// * `meta[2]`: which neighbours stand higher.
/// * `meta[3]`: 0 for most. Of ceilings, 1..=200 how much is asked of the roof, for the lens, and 255 where it is broken (fall6). 253 rock of
///   a cave (caves8, not in yet), 254 a raw face, where a block is out (walls7). 128..=238 is wild ground, and `meta[1]` and the rest of
///   this byte say which soils meet there: there are 7, so it gets no higher. 239..=252 are free.
/// * `pos[3]` of open country underfoot (kind 0, wild): its slope, two numbers in one. Once the slope has places of its own (surface6),
///   how rich the soil is, 0 to 1 (soil18). Of a wall of the yard: the yard's own level (soil18, not in yet).
/// * Locations of an instance: 0 `pos`, 1 `size`, 2 `meta`, 3 `lift`, 4 and 5 `lean`, 6 and 7 `nudge`, 8 `ends`. Between the stages: 0 `at`,
///   1 `uv`, 2 `meta`, 3 `size`, 4 `base`, 5 `lean`, 6 `real`, 7 `ends`.
/// * `lean` of a built wall, which has no slope: how far a band's top lies below the wall's top (east), and its foot above the wall's foot
///   (south), for the dark in the corners (shape18, not in yet).
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Slab { pos: [f32; 4], size: [f32; 2], meta: [u8; 4] }

/// Side of the tile map texture; every floor fits.
pub const MAP: usize = 128;
/// How far water lies below the ground around it.
pub const SUNK: f32 = 0.12;

const FLOOR: u8 = 0;
const CEILING: u8 = 1;
const WALL: u8 = 2; // + 0 facing east, 1 south, 2 west, 3 north
const WATER: u8 = 6;
/// With the kind in `meta[0]`: its foot stands in water, and its layer is of wood, which chars. 64 is kept for a second layer of wood.
const STANDS: u8 = 16;
const WOODEN: u8 = 32;
fn wooden(s: gem_matter::Stuff) -> u8 { if s == gem_matter::Stuff::Wood { WOODEN } else { 0 } }
/// The array layer ceilings start at.
pub const CEILINGS: u8 = 6;

#[derive(Default)]
pub struct Level {
    key: (u32, u32, i32, usize, u32), pub slabs: Vec<Slab>,
    /// r: solid, or up to 115 how thick smoke hangs there, g: height of round furniture / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0. A solid tile has nothing in g, its marks in b (`marks.rs`) and the light behind it in a (`behind.rs`), or on a land the height of its roof.
    pub texels: Vec<[u8; 4]>,
    pub biomes: Vec<u8>, pub ground: Vec<f32>, pub w: i32, pub h: i32,
    /// What is to be seen of the roof, by tile: `BROKEN` where it has come down, or how much is asked of it, 1 to `MOST`.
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

/// In `over`: the roof over a tile is down. And the most that a lens may say of one that is not.
pub const BROKEN: u8 = 255;
pub const MOST: u8 = 200;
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
            to.push(Slab { pos: [lo[0], lo[1], top - DEEP, top - DEEP], size: [hi[0] - lo[0], hi[1] - lo[1]], meta: [CEILING, CEILINGS + of, 0, 0] });
            for (side, at, wide) in [(0, [hi[0], lo[1]], hi[1] - lo[1]), (1, [lo[0], hi[1]], hi[0] - lo[0]), (2, lo, hi[1] - lo[1]), (3, lo, hi[0] - lo[0])] {
                to.push(Slab { pos: [at[0], at[1], top - DEEP, g], size: [wide, DEEP], meta: [WALL + side, of, 0, 0] });
            }
        }
    }
}

impl Level {
    /// "Same seed" goes from one run into the next on the very same floor. Its clock starts again, and only that tells them
    /// apart: whatever was drawn on the floor or on what stands there was the last run's. Before `build`.
    pub fn at(&mut self, time: f32) {
        if time < self.time { self.key = Default::default(); }
        self.time = time;
    }
    /// Rebuilds when the floor under us is another one (first), or a wall has come down (second).
    pub fn build(&mut self, f: &Floor) -> (bool, bool) {
        let key = (f.seed, f.depth, f.w * 1000 + f.h, f.opened.len() + 1000 * f.things.iter().filter(|t| gem_core::shards::pier(f, t).is_some()).count(),
            self.over.iter().enumerate().fold(0u32, |a, (i, k)| if *k == 0 { a } else { a.wrapping_mul(0x0100_0193) ^ (i as u32) << 8 ^ *k as u32 }));
        if key == self.key { return (false, false); }
        let new = (key.0, key.1, key.2) != (self.key.0, self.key.1, self.key.2);
        self.key = key;
        (self.w, self.h) = (f.w, f.h);
        self.flags.clear(); // so the tile map follows
        self.texels.clear();
        self.texels.resize(MAP * MAP, [255, 0, 0, 0]);
        self.ground.clone_from(&f.ground);
        self.biomes.clear();
        self.biomes.extend((0..f.tiles.len()).map(|i| f.built_at(i) as u8));

        self.slabs.clear();
        if f.is_land() { self.build_land(f); return (new, true); }
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // Where the ground, or the water, can be seen to be.
        let ground = |x: i32, y: i32| f.ground[id(x, y)] - if f.tiles[id(x, y)] == Tile::Water { SUNK } else { 0. };
        let ceil = |x: i32, y: i32| f.ceil[id(x, y)];
        let over = |x: i32, y: i32| self.over.get(id(x, y)).copied().unwrap_or(0);
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let (fx, fy, g, c, biome) = (x as f32, y as f32, ground(x, y), ceil(x, y), self.biomes[id(x, y)]);
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            self.slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR } | wooden(laid(f.built_at(id(x, y))).0), biome, low, 0] });
            self.slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), over(x, y)] });
            if over(x, y) == BROKEN { stubs(&mut self.slabs, f, x, y, |a, b| solid(f, a, b) || over(a, b) != BROKEN); }
            // The faces of whatever stands around, seen from here: whole walls, risers, and the drop of a lower ceiling.
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                let mut face = |from: f32, to: f32, ends: u8| if to > from + 0.005 {
                    self.slabs.push(Slab { pos: [at[0], at[1], from, f.ground[id(x, y)]], size: [1., to - from], meta: [WALL + k as u8 | wet as u8 * STANDS | wooden(faced(f.built_at(id(x, y)))), biome, ends, 0] });
                };
                if solid(f, a, b) {
                    // Along the wall: are the next tiles over walls that turn a corner here?
                    let (sx, sy) = (dy.abs(), dx.abs());
                    face(g, c, solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1 | 4 | 8);
                } else {
                    face(g, ground(a, b).min(c), 8);
                    face(ceil(a, b).max(g), c, 4);
                }
            }
        } }
        // What the roof stands on its pillars with.
        for t in &f.things { if let Some((from, to)) = gem_core::shards::pier(f, t) {
            const HALF: f32 = 0.25;
            let (g, biome) = (f.ground_at(t.x, t.y), self.biomes[f.idx(t.x, t.y)]);
            for (k, (dx, dy)) in [(HALF, -HALF), (-HALF, HALF), (-HALF, -HALF), (-HALF, -HALF)].into_iter().enumerate() {
                self.slabs.push(Slab { pos: [t.x + dx, t.y + dy, g + from, g], size: [HALF * 2., to - from], meta: [WALL + k as u8 | wooden(faced(f.built_at(f.idx(t.x, t.y)))), biome, 4, 0] });
            }
        } }
        (new, true)
    }

    /// A land with a sky. Every tile is a pile of what is solid and what is air, and wherever the air of one stands beside the
    /// solid of the next there is a face to see: so roofs have an outside, and hills a top.
    fn build_land(&mut self, f: &Floor) {
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < f.w && y < f.h;
        let sea = |x: i32, y: i32| !on(x, y) || f.tiles[id(x, y)] == Tile::Void;
        let foot = |i: usize| f.ground[i] - if f.tiles[i] == Tile::Water { SUNK } else { 0. };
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
                let over = |x: i32, y: i32, z: f32| !sea(x, y) && air(x, y).iter().all(|a| a.0 > z + 0.35 || a.1 < z + 0.3);
                let low = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (over(x + d.0, y + d.1, lo) as u8) << k);
                let wet = f.tiles[i] == Tile::Water;
                // The lie of it, from the ground on both sides, for light to fall on.
                let lean = |a: (i32, i32), b: (i32, i32)| {
                    let at = |d: (i32, i32)| if sea(x + d.0, y + d.1) { lo - 0.1 } else { air(x + d.0, y + d.1)[0].0 };
                    let (p, q) = (at(a) - lo, at(b) - lo);
                    let keep = |v: f32| if v.abs() < 1.2 { v } else { 0. };
                    (((keep(p) - keep(q)) * 0.5).clamp(-0.95, 0.95) * 63. + 64.).round()
                };
                let tilt = if own == 0 || wet { 64. * 128. + 64. } else { lean((-1, 0), (1, 0)) * 128. + lean((0, -1), (0, 1)) };
                self.slabs.push(Slab { pos: [fx, fy, lo, tilt], size: [1., 1.], meta: [if wet && k == 0 { WATER } else { FLOOR } | if own == 0 && !wet { wooden(laid(f.built_at(i)).0) } else { 0 }, if wet { 3 } else { packed }, if wet { ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | ((!sea(x + d.0, y + d.1) && f.tiles[id(x + d.0, y + d.1)] != Tile::Water) as u8) << k) } else { low }, spare | 128 * (own != 0 && !wet) as u8] });
                if hi < SKY {
                    let lower = ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (solid(f, x + d.0, y + d.1) as u8) << k);
                    self.slabs.push(Slab { pos: [fx, fy, hi, hi], size: [1., 1.], meta: [CEILING, if own == 0 { CEILINGS + biome } else { own | own << 3 | (own & 3) << 6 }, lower, if own == 0 { 0 } else { 128 | own | (own >> 2) << 3 | own << 4 }] });
                }
                for (s, (dx, dy)) in SIDES.into_iter().enumerate() {
                    let (a, b) = (x + dx, y + dy);
                    if sea(a, b) { continue; }
                    let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                    // What is solid in the next tile: below its air, and between its two airs.
                    let there = air(a, b);
                    let roof = there[1].1 > there[1].0;
                    let rock = soil(a, b) as u8;
                    for (from, to, foot) in [(lo - 9., there[0].0, true), (there[0].1, there[1].0, false)].into_iter().take(1 + roof as usize) {
                        let (from, to) = (from.max(lo), to.min(hi));
                        if to <= from + 0.005 { continue; }
                        let (sx, sy) = (dy.abs(), dx.abs());
                        let turn = |x: i32, y: i32| over(x, y, lo) as u8;
                        let ends = if to - from < 0.35 { 0 } else { turn(x - sx, y - sy) | turn(x + sx, y + sy) << 1 | (foot as u8) << 3 | ((hi < SKY) as u8) << 2 };
                        self.slabs.push(Slab { pos: [at[0], at[1], from, if rock == 0 { f.ground[id(a, b)].max(lo.min(f.ground[i])) } else { lo }], size: [1., to - from], meta: [WALL + s as u8 | if rock == 0 { wooden(faced(f.built_at(id(a, b)))) } else { 0 }, if rock == 0 { self.biomes[id(a, b)] } else { rock | rock << 3 | (rock & 3) << 6 }, ends, if rock == 0 { 0 } else { 128 | rock | (rock >> 2) << 3 | rock << 4 }] });
                    }
                }
            }
        } }
    }

    /// Follows doors and furniture. Returns whether the texture has to be sent again.
    pub fn update(&mut self, f: &Floor) -> bool {
        // Doors rise between flag changes, so their progress counts too.
        let open = f.doors.iter().fold(0u32, |a, d| a.wrapping_mul(31).wrapping_add((d.open * 255.) as u32));
        if self.flags == f.flags && open == self.open { return false; }
        self.flags.clone_from(&f.flags);
        self.open = open;
        let eighth = |h: f32| (h / 8. * 255.).round().clamp(0., 255.) as u8;
        for y in 0..f.h.min(MAP as i32) { for x in 0..f.w.min(MAP as i32) {
            let i = (y * f.w + x) as usize;
            self.texels[y as usize * MAP + x as usize] = if solid(f, x, y) { [255, 0, 0, if f.is_land() { ((f.ceil[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8 } else { 0 }] }
                else if f.is_land() && f.ceil[i] < SKY { [0, 0, eighth(f.ceil[i]).min(250), ((f.over[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] } else { [0, 0, eighth(f.ceil[i]), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] };
        } }
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            for (x, y) in d.tiles() { self.texels[y as usize * MAP + x as usize][2] = eighth(f.ground[(y * f.w + x) as usize] + d.open * DOOR_H); }
        }
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if f.flags[i] & ROUND == 0 { continue; }
            let h = match t.kind { k if gem_core::green::is_tree(k) => 3., ThingKind::Pillar => 8., ThingKind::Statue | ThingKind::Forge => 2., ThingKind::Cask | ThingKind::Barrel | ThingKind::Crate => 1., _ => continue };
            self.texels[(t.y as usize) * MAP + t.x as usize][1] = eighth(f.ground[i] + h).max(1);
        }
        true
    }

    pub fn ground_at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0. } else { self.ground[(y * self.w + x) as usize] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::Biome;

    #[test]
    fn a_kind_and_what_goes_with_it_share_a_byte() {
        const { assert!(WATER < STANDS && STANDS & WOODEN == 0 && (STANDS | WOODEN) & 64 == 0); }
        let (mut wood, mut stands) = (0, 0);
        for (seed, depth) in (1..4).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| (s, d))) {
            let mut l = Level::default();
            l.build(&Floor::generate(seed, depth, Default::default()));
            for s in &l.slabs {
                let (kind, first) = (s.meta[0] & 15, s.meta[0] & WOODEN != 0);
                assert!(kind <= WATER && s.meta[0] & 0xc0 == 0 && s.meta[3] == 0, "{:?}", s.meta);
                assert_eq!(first, kind != CEILING && s.meta[1] == Biome::Timber as u8);
                assert!(s.meta[0] & STANDS == 0 || (WALL..WATER).contains(&kind));
                wood += first as u32;
                stands += (s.meta[0] & STANDS != 0) as u32;
            }
        }
        assert!(wood > 0 && stands > 0, "{wood} {stands}");
    }
}
