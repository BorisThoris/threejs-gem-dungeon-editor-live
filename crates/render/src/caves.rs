//! How a place looks that nobody built. The rules go by tiles, and so does what is drawn; but here the corners of the tiles are
//! moved about, always out of the way of whoever walks, so that no wall runs straight, none stands plumb, and the roof hangs as
//! the ground lies. Its surface is `rock.wgsl`.

use crate::level::{CEILING, CEILINGS, EDGES, FLOOR, SUNK, Slab, WALL, WATER, leans, lifts, riser, snap, solid};
use gem_core::land::Soil;
use gem_core::map::{Floor, Tile, is_hung};

/// What a slab says in `meta[3]` when nobody made what it shows.
const CAVE: u8 = 253;
/// Half a tile, the most a corner is moved, in the bytes it is written in.
const HALF: f32 = 127.;
/// How far the rock stands back at the foot, half way up and under the roof: at least, and by how much more here and there.
const BACK: [(f32, f32); 3] = [(0., 0.22), (0.14, 0.3), (0., 0.26)];

pub struct Caves<'a> { f: &'a Floor, /// Corners that stay, for something hangs beside them.
    kept: Vec<bool> }
impl<'a> Caves<'a> {
    pub fn of(f: &'a Floor) -> Caves<'a> {
        let mut kept = vec![];
        if !f.is_land() && !f.soil.is_empty() {
            kept.resize(((f.w + 1) * (f.h + 1)) as usize, false);
            for t in f.things.iter().filter(|t| is_hung(t.kind)) { for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { kept[((t.y as i32 + b) * (f.w + 1) + t.x as i32 + a) as usize] = true; } }
        }
        Caves { f, kept }
    }
    /// Is this open ground that nobody made?
    pub fn has(&self, x: i32, y: i32) -> bool { !self.kept.is_empty() && !solid(self.f, x, y) && self.f.soil[(y * self.f.w + x) as usize] != Soil::Built }

    /// Where a corner of the tiles really is: how far east and south of where it should be, at one of the three heights.
    fn moved(&self, x: i32, y: i32, high: usize) -> [i8; 2] {
        const ROUND: [(i32, i32); 4] = [(-1, -1), (1, -1), (-1, 1), (1, 1)];
        let tile = |d: (i32, i32)| (x + (d.0 - 1) / 2, y + (d.1 - 1) / 2);
        if self.kept[(y * (self.f.w + 1) + x) as usize] { return [0; 2]; }
        let (mut rock, mut to) = (0, (0, 0));
        for d in ROUND {
            let (a, b) = tile(d);
            if solid(self.f, a, b) { rock += 1; to = (to.0 + d.0, to.1 + d.1); } else if !self.has(a, b) { return [0; 2]; }
        }
        let roll = { let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ (high as u32 + 1).wrapping_mul(0xc2b2_ae35); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); ((h ^ h >> 13) >> 8 & 0xffff) as f32 / 65535. };
        let far = BACK[high].0 + BACK[high].1 * roll;
        // Along a wall, into it. A corner that sticks out is worn off; one that goes in is filled up a little.
        let far = match rock { 1 => far + 0.1, 2 => far, 3 => -0.1 - 0.16 * roll, _ => 0. };
        [to.0, to.1].map(|t| (t.signum() as f32 * far * 2. * HALF) as i8)
    }

    /// How high the roof is at a corner. What is built there has the say, and the lowest of it.
    fn roof(&self, x: i32, y: i32) -> f32 {
        let (mut sum, mut n, mut level) = (0., 0., f32::MAX);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if solid(self.f, a, b) { continue; }
            let c = self.f.ceil[(b * self.f.w + a) as usize];
            if self.has(a, b) { (sum, n) = (sum + c, n + 1.); } else { level = level.min(c); }
        }
        snap(if level < f32::MAX { level } else { sum / f32::max(n, 1.) })
    }

    /// Everything seen from one tile. `lie`: the corners of the ground.
    pub fn build(&self, x: i32, y: i32, biome: u8, lie: &dyn Fn(i32, i32) -> [f32; 4], slabs: &mut Vec<Slab>) {
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        const AT: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let f = self.f;
        let i = (y * f.w + x) as usize;
        let wet = f.tiles[i] == Tile::Water;
        let (fx, fy, g, c) = (x as f32, y as f32, f.ground[i] - if wet { SUNK } else { 0. }, f.ceil[i]);
        let own = lie(x, y);
        let over = |a: i32, b: i32| if self.has(a, b) { AT.map(|(p, q)| self.roof(a + p, b + q)) } else { [f.ceil[(b * f.w + a) as usize]; 4] };
        let roof = over(x, y);
        let at = |high: usize| AT.map(|(p, q)| self.moved(x + p, y + q, high));
        let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
        // Water laps at whatever is not water; ground is only dark where rock stands on it.
        let edge = if wet { mask(&|a, b| solid(f, a, b) || f.tiles[(b * f.w + a) as usize] != Tile::Water) } else { mask(&|a, b| solid(f, a, b)) };
        slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR }, biome, edge, CAVE], lift: lifts(g, own), lean: if wet { Default::default() } else { leans(f, x, y) }, nudge: at(0) });
        slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b)), CAVE], lift: lifts(c, roof), nudge: at(2), ..Default::default() });
        for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
            let (a, b) = (x + dx, y + dy);
            let ends = EDGES[k].0;
            let from = [fx + (dx > 0) as u8 as f32, fy + (dy > 0) as u8 as f32];
            let face = |low: [f32; 2], high: [f32; 2], layers: (usize, usize), by: u8| {
                let (z0, z1) = (low[0].min(low[1]), high[0].max(high[1]));
                if z1 < z0 + 0.005 { return None; }
                let (t, u) = (lifts(z1, [high[0], high[1], 0., 0.]), lifts(z0, [low[0], low[1], 0., 0.]));
                let (over, under) = (at(layers.1), at(layers.0));
                Some(Slab { pos: [from[0], from[1], z0, f.ground[i]], size: [1., z1 - z0], meta: [WALL + k as u8, biome, by, CAVE], lift: [t[0], t[1], u[0], u[1]], nudge: [over[ends[0]], over[ends[1]], under[ends[0]], under[ends[1]]], ..Default::default() })
            };
            let (low, high) = (ends.map(|c| own[c]), ends.map(|c| roof[c]));
            if solid(f, a, b) {
                let (sx, sy) = (dy.abs(), dx.abs());
                let turns = solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1;
                // Bent at a height of each corner's own.
                let mid = [0, 1].map(|n| { let (p, q) = AT[ends[n]]; snap(low[n] + (high[n] - low[n]) * (0.36 + 0.26 * ((((x + p) * 31 + (y + q) * 17) % 11 + 11) % 11) as f32 / 10.)) });
                slabs.extend(face(low, mid, (0, 1), turns | 8));
                slabs.extend(face(mid, high, (1, 2), turns | 4));
            } else {
                if let Some((z0, z1, lift)) = riser(own, lie(a, b), k) {
                    let foot = at(0);
                    slabs.push(Slab { pos: [from[0], from[1], z0, f.ground[i]], size: [1., z1 - z0], meta: [WALL + k as u8, biome, 0, CAVE], lift, nudge: [foot[ends[0]], foot[ends[1]], foot[ends[0]], foot[ends[1]]], ..Default::default() });
                }
                let next = over(a, b);
                let hangs = EDGES[k].1.map(|c| next[c]);
                if hangs[0] < high[0] - 0.005 || hangs[1] < high[1] - 0.005 { slabs.extend(face([hangs[0].min(high[0]), hangs[1].min(high[1])], high, (2, 2), 4)); }
            }
        }
    }
}
