//! The floor's own shape: walls, paving, ceilings and water as one buffer of instances, and the small tile map that shadows
//! are read from.

use bytemuck::{Pod, Zeroable};
use gem_core::map::{DOOR_H, DoorKind, Floor, ROUND, ThingKind, Tile};
use gem_core::tread::{faced, laid};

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
/// With the kind in `meta[0]`: its foot stands in water, and its layer is of wood, which chars. 64 is kept for a second layer of wood.
const STANDS: u8 = 16;
const WOODEN: u8 = 32;
fn wooden(s: gem_matter::Stuff) -> u8 { if s == gem_matter::Stuff::Wood { WOODEN } else { 0 } }
/// The array layer ceilings start at.
pub const CEILINGS: u8 = 6;

#[derive(Default)]
pub struct Level {
    key: (u32, u32, i32, usize), pub slabs: Vec<Slab>,
    /// r: solid, or up to 115 how thick smoke hangs there, g: height of round furniture / 8, b: height of the opening overhead / 8, a: (the ground + 2) / 8, rounded up,
    /// since sunken floors go below 0. A solid tile has nothing in g, its marks in b (`marks.rs`) and the light behind it in a (`behind.rs`).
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

impl Level {
    /// "Same seed" goes from one run into the next on the very same floor. Its clock starts again, and only that tells them
    /// apart: whatever was drawn on the floor or on what stands there was the last run's. Before `build`.
    pub fn at(&mut self, time: f32) {
        if time < self.time { self.key = Default::default(); }
        self.time = time;
    }
    /// Rebuilds when the floor under us is another one (first), or a wall has come down (second).
    pub fn build(&mut self, f: &Floor) -> (bool, bool) {
        let key = (f.seed, f.depth, f.w * 1000 + f.h, f.opened.len() + 1000 * f.things.iter().filter(|t| gem_core::shards::pier(f, t).is_some()).count());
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
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        for y in 0..f.h { for x in 0..f.w {
            if solid(f, x, y) { continue; }
            let (fx, fy, g, c, biome) = (x as f32, y as f32, ground(x, y), ceil(x, y), self.biomes[id(x, y)]);
            let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
            let wet = f.tiles[id(x, y)] == Tile::Water;
            let low = mask(&|a, b| solid(f, a, b) || ground(a, b) > g + 0.01);
            self.slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR } | wooden(laid(f.built_at(id(x, y))).0), biome, low, 0] });
            self.slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b) || ceil(a, b) < c - 0.01), 0] });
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
        for d in f.doors.iter().filter(|d| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            for (x, y) in d.tiles() { self.texels[y as usize * MAP + x as usize][2] = eighth(f.ground[(y * f.w + x) as usize] + d.open * DOOR_H); }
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

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::Biome;

    #[test]
    fn a_kind_and_what_goes_with_it_share_a_byte() {
        const { assert!(WATER < STANDS && STANDS & WOODEN == 0 && (STANDS | WOODEN) & 64 == 0); }
        let (mut wood, mut stands) = (0, 0);
        for (seed, depth) in (1..4).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| (s, d))) {
            let mut w = gem_core::World::new(seed, gem_core::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            let mut l = Level::default();
            l.build(&w.floor);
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
