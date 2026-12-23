//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use bytemuck::{Pod, Zeroable};
use gem_core::map::{Biome, DOOR_H, DoorKind, Floor, ROUND, ThingKind, Tile};

/// One rectangle for `level.wgsl`. `pos[3]` is the height of the ground its wall stands on.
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
/// The array layer ceilings start at.
pub const CEILINGS: u8 = 6;

#[derive(Default)]
pub struct Level {
    key: (u32, u32, i32, usize), pub slabs: Vec<Slab>,
    /// r: solid, g: height of round furniture / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0.
    pub texels: Vec<[u8; 4]>,
    pub biomes: Vec<u8>, pub ground: Vec<f32>, pub w: i32, pub h: i32,
    flags: Vec<u8>, open: u32, /// How far on the run was when last seen.
    time: f32,
}

/// A cracked wall nobody has broken is a wall in every way that can be seen.
pub fn solid(f: &Floor, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= f.w || y >= f.h { return true; }
    let i = (y * f.w + x) as usize;
    !f.tiles[i].open() || f.door_at[i] >= 0 && { let d = &f.doors[f.door_at[i] as usize]; d.kind == DoorKind::Crack && d.open == 0. }
}

/// Where on a wall something hit it, and which way that wall faces; None if it was something else.
pub fn struck(f: &Floor, x: f32, y: f32) -> Option<((f32, f32), (f32, f32))> {
    let at = |x: f32, y: f32| solid(f, x.floor() as i32, y.floor() as i32);
    if at(x, y) {
        // Just inside it: out by the nearest side that is open.
        let (u, v) = (x.rem_euclid(1.), y.rem_euclid(1.));
        return [(u, (-1., 0.)), (1. - u, (1., 0.)), (v, (0., -1.)), (1. - v, (0., 1.))].into_iter()
            .filter(|(_, n)| !at(x + n.0, y + n.1)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(d, n)| ((x + n.0 * d, y + n.1 * d), n));
    }
    [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)].into_iter().find(|n| at(x - n.0 * 0.3, y - n.1 * 0.3)).map(|n: (f32, f32)| {
        let flat = |p: f32, n: f32| if n > 0. { p.floor() } else if n < 0. { p.ceil() } else { p };
        ((flat(x, n.0), flat(y, n.1)), n)
    })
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
        let broken = f.doors.iter().filter(|d| d.kind == DoorKind::Crack && d.open > 0.).count();
        let key = (f.seed, f.depth, f.w * 1000 + f.h, broken);
        if key == self.key { return (false, false); }
        let new = (key.0, key.1, key.2) != (self.key.0, self.key.1, self.key.2);
        self.key = key;
        (self.w, self.h) = (f.w, f.h);
        self.flags.clear(); // so the tile map follows
        self.texels.clear();
        self.texels.resize(MAP * MAP, [255, 0, 0, 0]);
        self.ground.clone_from(&f.ground);
        // Passages belong to whichever room is nearest.
        self.biomes.clear();
        self.biomes.extend((0..f.tiles.len()).map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            if f.room_at[i] >= 0 { return f.rooms[f.room_at[i] as usize].biome as u8; }
            f.rooms.iter().min_by_key(|r| { let (dx, dy) = ((r.x - x).max(x - r.x - r.w + 1).max(0), (r.y - y).max(y - r.y - r.h + 1).max(0)); dx * dx + dy * dy }).map_or(Biome::Stone, |r| r.biome) as u8
        }));

        self.slabs.clear();
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        // Where the ground, or the water, can be seen to be.
        let ground = |x: i32, y: i32| f.ground[id(x, y)] - if f.tiles[id(x, y)] == Tile::Water { SUNK } else { 0. };
        let ceil = |x: i32, y: i32| f.ceil[id(x, y)];
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let (fx, fy, g, c, biome) = (x as f32, y as f32, ground(x, y), ceil(x, y), self.biomes[id(x, y)]);
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            self.slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR }, biome, low, 0] });
            self.slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), 0] });
            // The faces of whatever stands around, seen from here: whole walls, risers, and the drop of a lower ceiling.
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, b) = (x + dx, y + dy);
                let at = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
                let mut face = |from: f32, to: f32, ends: u8| if to > from + 0.005 {
                    self.slabs.push(Slab { pos: [at[0], at[1], from, f.ground[id(x, y)]], size: [1., to - from], meta: [WALL + k as u8, biome, ends, 0] });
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
        (new, true)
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
            self.texels[y as usize * MAP + x as usize] = if solid(f, x, y) { [255, 0, 0, 0] } else { [0, 0, eighth(f.ceil[i]), ((f.ground[i] + 2.) / 8. * 255.).ceil().clamp(0., 255.) as u8] };
        } }
        for d in f.doors.iter().filter(|d| d.kind != DoorKind::Crack) {
            for (x, y) in d.tiles() { self.texels[y as usize * MAP + x as usize][2] = eighth(f.ground[(y * f.w + x) as usize] + d.open * DOOR_H); }
        }
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if f.flags[i] & ROUND == 0 { continue; }
            let h = match t.kind { ThingKind::Pillar => 8., ThingKind::Statue => 2., ThingKind::Barrel | ThingKind::Crate => 1., _ => continue };
            self.texels[(t.y as usize) * MAP + t.x as usize][1] = eighth(f.ground[i] + h).max(1);
        }
        true
    }

    pub fn ground_at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.floor() as i32, y.floor() as i32);
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0. } else { self.ground[(y * self.w + x) as usize] }
    }
}
