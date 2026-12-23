//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use bytemuck::{Pod, Zeroable};
use gem_core::map::{DOOR_H, DoorKind, Floor, ROUND, ThingKind, Tile};

/// One rectangle for `level.wgsl`. `pos[3]` is the height of the ground its wall stands on.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Slab { pub(crate) pos: [f32; 4], pub(crate) size: [f32; 2], /// Kind, layer, what is beside it, and whether it was inside until somebody broke it.
    pub(crate) meta: [u8; 4] }

/// Side of the tile map texture; every floor fits.
pub const MAP: usize = 128;
/// How far water lies below the ground around it.
pub const SUNK: f32 = 0.12;

pub(crate) const FLOOR: u8 = 0;
pub(crate) const CEILING: u8 = 1;
pub(crate) const WALL: u8 = 2; // + 0 facing east, 1 south, 2 west, 3 north
const WATER: u8 = 6;
/// The array layer ceilings start at.
pub const CEILINGS: u8 = 6;

#[derive(Default)]
pub struct Level {
    key: (u32, u32, i32, usize, u32, u32), pub slabs: Vec<Slab>,
    /// r: solid, or up to 115 how thick smoke hangs there, g: height of round furniture / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0.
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
            self.over.iter().enumerate().fold(0u32, |a, (i, k)| if *k == 0 { a } else { a.wrapping_mul(0x0100_0193) ^ (i as u32) << 8 ^ *k as u32 }), f.walls.rev);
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
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // Where the ground, or the water, can be seen to be.
        let ground = |x: i32, y: i32| f.ground[id(x, y)] - if f.tiles[id(x, y)] == Tile::Water { SUNK } else { 0. };
        let ceil = |x: i32, y: i32| f.ceil[id(x, y)];
        let over = |x: i32, y: i32| self.over.get(id(x, y)).copied().unwrap_or(0);
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        // Walls that are not whole any more draw themselves.
        let bitten = |x: i32, y: i32| !f.walls.of.is_empty() && f.walls.at(x, y).is_some();
        for w in &f.walls.of { crate::masonry::blocks(f, w, self.biomes[id(w.x, w.y)], &mut self.slabs); }
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let (fx, fy, g, c, biome) = (x as f32, y as f32, ground(x, y), ceil(x, y), self.biomes[id(x, y)]);
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            self.slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR }, biome, low, 0] });
            if !bitten(x, y) { self.slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), over(x, y)] }); }
            if over(x, y) == BROKEN && !bitten(x, y) { stubs(&mut self.slabs, f, x, y, |a, b| solid(f, a, b) || over(a, b) != BROKEN); }
            // The faces of whatever stands around, seen from here: whole walls, risers, and the drop of a lower ceiling.
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                let mut face = |from: f32, to: f32, ends: u8| if to > from + 0.005 {
                    self.slabs.push(Slab { pos: [at[0], at[1], from, f.ground[id(x, y)]], size: [1., to - from], meta: [WALL + k as u8, biome, ends, 0] });
                };
                if bitten(x, y) || bitten(a, b) {
                    if !solid(f, a, b) { face(g, ground(a, b).min(c), 8); }
                } else if solid(f, a, b) {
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
                self.slabs.push(Slab { pos: [t.x + dx, t.y + dy, g + from, g], size: [HALF * 2., to - from], meta: [WALL + k as u8, biome, 4, 0] });
            }
        } }
        (new, true)
    }

    /// Follows doors and furniture. Returns whether the texture has to be sent again.
    pub fn update(&mut self, f: &Floor) -> bool {
        // Doors rise between flag changes, so their progress counts too.
        let open = f.doors.iter().fold(0u32, |a, d| a.wrapping_mul(31).wrapping_add((d.open * 255.) as u32)).wrapping_add(f.walls.rev.wrapping_mul(0x9e37_79b1));
        if self.flags == f.flags && open == self.open { return false; }
        self.flags.clone_from(&f.flags);
        self.open = open;
        let eighth = |h: f32| (h / 8. * 255.).round().clamp(0., 255.) as u8;
        for y in 0..f.h.min(MAP as i32) { for x in 0..f.w.min(MAP as i32) {
            let i = (y * f.w + x) as usize;
            self.texels[y as usize * MAP + x as usize] = if solid(f, x, y) { [255, 0, 0, 0] } else { [0, 0, eighth(f.ceil[i]), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] };
        } }
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            for (x, y) in d.tiles() { self.texels[y as usize * MAP + x as usize][2] = eighth(f.ground[(y * f.w + x) as usize] + d.open * DOOR_H); }
        }
        // A hole in a wall is an opening over a sill.
        for w in &f.walls.of {
            let i = (w.y * f.w + w.x) as usize;
            if let Some((from, to)) = w.hole().filter(|_| !f.tiles[i].open() && f.flags[i] & gem_core::map::OPAQUE == 0) { self.texels[w.y as usize * MAP + w.x as usize] = [0, eighth(from), eighth(to), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8]; }
        }
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if f.flags[i] & ROUND == 0 { continue; }
            let h = match t.kind { ThingKind::Pillar => 8., ThingKind::Statue | ThingKind::Forge => 2., ThingKind::Cask | ThingKind::Barrel | ThingKind::Crate => 1., _ => continue };
            self.texels[(t.y as usize) * MAP + t.x as usize][1] = eighth(f.ground[i] + h).max(1);
        }
        true
    }

    pub fn ground_at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0. } else { self.ground[(y * self.w + x) as usize] }
    }
}
