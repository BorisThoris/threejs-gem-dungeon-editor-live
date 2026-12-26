//! How a place looks that nobody built. The rules go by tiles, and so does what is drawn; but the corners of the tiles are moved
//! about as `Form` says, so that no wall runs straight and none stands plumb, and the roof hangs as the ground lies. Its surface is
//! on the page of `pages`, a strip to a face, as `rock` in core tells it, and `rock.wgsl` reads it there.

use crate::level::{CEILING, CEILINGS, EDGES, FLOOR, SKIN, SUNK, Slab, toothed, WALL, WATER, bent, leans, lifts, snap, solid};
use gem_core::form::Form;
use crate::fields::Face;
use crate::pages::Pages;
use gem_core::land::Soil;
use gem_core::map::{Floor, Tile};
use gem_core::rock::{GROUND, ROOF};
use gem_core::sod::LUMPS;

/// What a slab says in `meta[3]` when nobody made what it shows.
pub(crate) const CAVE: u8 = 253;
/// Rows of lumps a strip has more of at a time, so that a hand's breadth dug out of the ground does not ask for another.
const STEP: i32 = 8;
/// The corners of a tile.
const AT: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

pub struct Caves<'a> { f: &'a Floor, form: &'a Form, any: bool, /// Tiles with a shaft over them. The roof round one hangs as if that were not there.
    shafts: &'a [usize], /// Where the roof has come down, and how much lower than it was built a bed of it hangs that is on its way.
    gone: &'a dyn Fn(i32, i32) -> bool, sags: &'a dyn Fn(i32, i32) -> f32 }
impl<'a> Caves<'a> {
    pub fn of(f: &'a Floor, form: &'a Form, shafts: &'a [usize], gone: &'a dyn Fn(i32, i32) -> bool, sags: &'a dyn Fn(i32, i32) -> f32) -> Caves<'a> { Caves { f, form, any: !f.is_land() && !f.soil.is_empty(), shafts, gone, sags } }
    fn shaft(&self, x: i32, y: i32) -> bool { self.shafts.contains(&((y * self.f.w + x) as usize)) || (self.gone)(x, y) }
    /// Is this open ground that nobody made?
    pub fn has(&self, x: i32, y: i32) -> bool { self.any && self.f.wild(x, y) }

    /// Do the stones of a wall that nobody finished stand before one end of this rock, `(a, b)`, seen from the open tile `(x, y)`? `s`:
    /// that end, along the face.
    fn behind(&self, (x, y): (i32, i32), (a, b): (i32, i32), s: i32) -> bool {
        // The room is beside the rock there, and sees it on this side.
        let (dx, dy) = (a - x, b - y);
        let (p, q) = (a + dy.abs() * s, b + dx.abs() * s);
        if solid(self.f, p, q) || self.has(p, q) { return false; }
        let k = [(-1, 0), (0, -1), (1, 0), (0, 1)].iter().position(|d| (p + d.0, q + d.1) == (a, b)).unwrap();
        toothed(self.form, self.f, p, q, k)[(dx + dy < 0) as usize]
    }

    /// How high the roof is at a corner. What is built there has the say, and the lowest of it.
    fn roof(&self, x: i32, y: i32) -> f32 {
        let (mut sum, mut n, mut level) = (0., 0., f32::MAX);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if solid(self.f, a, b) || self.shaft(a, b) { continue; }
            let c = self.f.ceil[(b * self.f.w + a) as usize];
            if self.has(a, b) { (sum, n) = (sum + c, n + 1.); } else { level = level.min(c); }
        }
        snap(if level < f32::MAX { level } else { sum / f32::max(n, 1.) })
    }

    /// The highest the roof comes over a tile. By the middle of it alone its own slope would throw a shadow on itself.
    pub fn top(&self, x: i32, y: i32) -> f32 { if self.shaft(x, y) { return self.f.ceil[(y * self.f.w + x) as usize]; } AT.iter().map(|(p, q)| self.roof(x + p, y + q)).fold(f32::MIN, f32::max) + 0.06 }

    /// Everything seen from one tile. `lie`: the corners of the ground.
    pub fn build(&self, x: i32, y: i32, biome: u8, lie: &dyn Fn(i32, i32) -> [f32; 4], ceil: &dyn Fn(i32, i32) -> f32, slabs: &mut Vec<Slab>, pages: &mut Pages) {
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        let f = self.f;
        let i = (y * f.w + x) as usize;
        let wet = f.tiles[i] == Tile::Water;
        let (fx, fy, g, c) = (x as f32, y as f32, snap(f.ground[i] - if wet { SUNK } else { 0. }), snap(ceil(x, y)));
        let own = lie(x, y);
        let over = |a: i32, b: i32| if self.has(a, b) && !self.shaft(a, b) { { let sag = (self.sags)(a, b); AT.map(|(p, q)| self.roof(a + p, b + q) - sag) } } else { [snap(ceil(a, b)); 4] };
        let roof = over(x, y);
        let round = AT.map(|(p, q)| self.form.corner(x + p, y + q));
        let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
        // Water laps at whatever is not water; ground is only dark where rock stands on it.
        let edge = if wet { mask(&|a, b| solid(f, a, b) || f.tiles[(b * f.w + a) as usize] != Tile::Water) } else { mask(&|a, b| solid(f, a, b)) };
        let mut flat = |side: usize| pages.face(Face { at: (x, y), side, low: 0, high: LUMPS, soil: Soil::Rock });
        let (ground, above) = (flat(GROUND), if (self.gone)(x, y) { Default::default() } else { flat(ROOF) });
        slabs.push(Slab { pos: [fx, fy, g, g], size: [1., 1.], meta: [if wet { WATER } else { FLOOR }, biome, edge, CAVE], lift: lifts(g, own), lean: if wet { Default::default() } else { leans(f, x, y) }, nudge: round.map(|c| c.foot), ends: ground, ..Default::default() });
        // Over a roof that is gone the ground draws itself.
        if !(self.gone)(x, y) { slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b)), CAVE], lift: lifts(c, roof), nudge: round.map(|c| c.head), ends: above, ..Default::default() }); }
        for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
            let (a, b) = (x + dx, y + dy);
            let ends = EDGES[k].0;
            let (low, high) = (ends.map(|c| own[c]), ends.map(|c| roof[c]));
            let mut face = |low: [f32; 2], high: [f32; 2], by: u8, less: [f32; 2]| {
                let from = slabs.len();
                bent(self.form, slabs, (x, y), k, low, high, f.ground[i], [WALL + k as u8, biome, by, CAVE], [0; 2], less);
                if slabs.len() == from { return; }
                let (lo, hi) = ((low[0].min(low[1]) * LUMPS as f32 / STEP as f32).floor() as i32 * STEP, (high[0].max(high[1]) * LUMPS as f32 / STEP as f32).ceil() as i32 * STEP);
                let ends = pages.face(Face { at: (a, b), side: (k + 2) % 4, low: lo, high: hi - lo, soil: Soil::Rock });
                for s in slabs[from..].iter_mut().filter(|s| s.meta[3] == CAVE) { s.ends = ends; }
            };
            if solid(f, a, b) {
                let (sx, sy) = (dy.abs(), dx.abs());
                face(low, high, solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1 | 4 | 8, [-1, 1].map(|s| if self.behind((x, y), (a, b), s) { SKIN } else { 0. }));
            } else {
                let (up, hangs) = (lie(a, b), over(a, b));
                face(low, EDGES[k].1.map(|c| up[c]), 0, [0.; 2]);
                face([0, 1].map(|n| hangs[EDGES[k].1[n]].min(high[n])), high, 4, [0.; 2]);
            }
        }
    }
}
