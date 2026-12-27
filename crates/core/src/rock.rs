//! Rock that nobody cut to a shape: the walls, the roof and the ground of caves. Which rock it is `layers` says: a cave lies in whatever bed
//! of the hill is that deep down, and may cut through two or three. How it has broken follows from the bed: chalk is massive, slate splits
//! in sheets, coal in cubes. It is a sum of the place, so beds and joints go round a corner, from the wall on into the ground, and inside
//! whatever is dug out of it. How wet it is comes from the bed, the water that stands by it and what runs in the ground there (`nature`).
//!
//! Whoever draws a cave or asks what is there asks here. Nothing of it is kept.

use gem_matter::same::{Alike, Same};
use crate::land::{SUNK, Soil, dice, lumps, rise};
use crate::layers::{Bed, Layers, Lies, Run};
use crate::map::{DoorKind, Floor, Tile};
use crate::nature::Bent;
use crate::sod::LUMPS;
use crate::tuning::{layers::{ABOUT, YARD}, lie::CELLS};
use gem_matter::Stuff;
use crate::tuning::rock::*;
use crate::tuning::sod::{CLIMBS, WET_FROM};
use std::collections::BTreeMap;

/// Which way a face looks, as in `Floor::sod_face`; and these two lie.
pub const ROOF: usize = 4;
pub const GROUND: usize = 5;

/// A lump of rock, as `sod::Lump` is one of open ground: which bed it is of, how far it stands out, in quarters of a grain, how light of its
/// kind, 0 to 7, and how damp, 0 to 15.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chunk { pub of: Bed, pub stuff: Stuff, pub high: i8, pub tone: u8, pub damp: u8 }

/// How a bed breaks. `sheets`: how many it has to a tile of height, and `told` how much one differs from the next in how light it is. `joint`: how
/// far it is from one crack across them to the next, in lumps, and `gapes` how much of those has opened. `faces`: how steep its broken faces
/// stand to each other. `specks`: how much one lump differs from the next.
pub struct Breaks { pub sheets: f32, pub told: f32, pub joint: f32, pub gapes: f32, pub faces: f32, pub specks: f32 }

/// The rock about one tile, with what has been asked of the beds.
pub(crate) struct Mass<'a> { origin: [i32; 3], layers: &'a Layers, seed: u32, columns: BTreeMap<(i32, i32), Vec<Run>>, /// From which cell to which it is asked.
    from: i32, to: i32 }
impl<'a> Mass<'a> {
    pub(crate) fn new(f: &'a Floor, low: f32, high: f32) -> Self {
        let scale = CELLS as f32;
        Self { origin: f.rock_origin(), layers: f.layers.get_or_init(|| Layers::new(f.seed)), seed: f.seed ^ 0x40c, columns: BTreeMap::new(),
            from: (low * scale).floor() as i32 - 2, to: (high * scale).ceil() as i32 + 2 }
    }

    pub(crate) fn ground(f: &'a Floor, corners: [f32; 4]) -> Self {
        let (low, high) = corners.into_iter().fold((f32::MAX, f32::MIN), |(low, high), z| (low.smaller(z), high.larger(z)));
        Self::new(f, low, high)
    }

    /// The exposed material of a horizontal lump, drawn at the same height as the ground.
    pub(crate) fn exposed(&mut self, u: i32, v: i32, z: f32) -> Chunk {
        let l = LUMPS as f32;
        let p = [(u as f32 + 0.5) / l, (v as f32 + 0.5) / l, below(z)];
        let is = self.lies(p);
        self.chunk(u, v, z * l, is)
    }


    /// Which bed is at a lump. A floor hangs with its way in under the gate, and about as deep as `DOWN` says.
    fn lies(&mut self, p: [f32; 3]) -> Lies {
        let [x, y, z] = rock_cells(p);
        let [ax, ay, down] = self.origin;
        let (layers, from, to) = (&self.layers, self.from, self.to);
        let runs = self.columns.entry((x, y)).or_insert_with(|| layers.column(x + ax, y + ay, from + down, to + down));
        runs.iter().find(|r| (r.low..r.high).contains(&(z + down))).map_or(runs[0].is, |r| r.is)
    }
    /// A lump that many to the east, south and up.
    fn chunk(&mut self, u: i32, v: i32, w: f32, is: Lies) -> Chunk {
        let s = self.seed;
        let stuff = is.stuff();
        let b = &BREAKS[is.bed as usize];
        let (x, y) = (u as f32, v as f32);
        let part = |k: f32| k - k.floor();
        let fine = dice(s ^ 7 ^ (w.floor() as i32 as u32).wrapping_mul(0x9e37), u, v);
        // Sheets lie as the hill has bent them.
        let bent = BENT * lumps(s ^ 40, u, v, 90.) + 0.3 * lumps(s ^ 42, u, v, 11.);
        let h = (w / LUMPS as f32 + bent) * b.sheets;
        let sheet = h.floor() as i32;
        // Two ways it has cracked, neither upright and neither straight. Every crack begins somewhere and ends again.
        let a = dice(s, 43, 0) * std::f32::consts::PI;
        let (c, n) = (a.cosine(), a.sine());
        let wob = WOBBLES * (lumps(s ^ 44, u, v, 38.) + lumps(s ^ 45, u + v, w as i32, 30.) - 1.);
        let across = [x * c + y * n + w * LEANS + wob, y * c - x * n - w * LEANS * 0.6 + wob];
        let mut near = f32::MAX;
        let mut block = [0; 2];
        let mut face = 0.;
        for k in 0..2 {
            let t = across[k] / b.joint + 0.4 * dice(s ^ 46, (across[k] / b.joint).floor() as i32, k as i32);
            block[k] = t.floor() as i32;
            let far = part(t).smaller(1. - part(t)) * b.joint;
            // How far it has opened there, along itself and up and down.
            let nth = (t + 0.5).floor() as i32;
            let open = lumps(s ^ 47 ^ (nth as u32).wrapping_mul(97), across[1 - k] as i32, w as i32, 26.);
            let gapes = b.gapes + (1. - is.sound as f32 / 255.) * SHATTERED;
            if open < gapes { near = near.smaller(far / (0.6 + 1.6 * (gapes - open))); }
            let steep = dice(s ^ 48, block[k], sheet.div_euclid(3) * 2 + k as i32) - 0.5;
            face += steep * (part(t) - 0.5) * b.joint;
        }
        let own = dice(s ^ 49, block[0].wrapping_mul(7919) ^ sheet.div_euclid(3), block[1]);
        let wet = is.wet as f32 / 255. * SEEPS;
        if near < 0.75 { return Chunk { of: is.bed, stuff, high: -14, tone: 0, damp: ((wet + 0.3).smaller(1.) * 15.) as u8 }; }
        // A sheet stands out over the one below it, here and there.
        let step = 6. * (dice(s ^ 50, sheet, 1) - 0.5) * (1. - b.specks).larger(0.);
        let high = face * b.faces + step + 3. * (lumps(s ^ 51, u, v + w as i32, 5.) - 0.5) + 2. * b.specks * (fine - 0.5);
        let tone = 3.4 + b.told * (dice(s ^ 52, sheet, 2) - 0.5) + 2.2 * (own - 0.5) + 2.4 * (lumps(s ^ 53, u, v - w as i32, 13.) - 0.5) + b.specks * 5. * (fine - 0.5) - if near < 1.6 { 1.2 } else { 0. };
        Chunk { of: is.bed, stuff, high: high.round().clamp(-60., 60.) as i8, tone: tone.round().clamp(0., 7.) as u8, damp: (wet * 15.) as u8 }
    }
}

impl Floor {
    /// Is this open ground below that nobody made?
    pub fn wild(&self, x: i32, y: i32) -> bool {
        if self.is_land() || self.soil.is_empty() || x < 0 || y < 0 || x >= self.w || y >= self.h { return false; }
        !self.shut(x, y) && self.soil[(y * self.w + x) as usize] != Soil::Built
    }
    /// A cracked wall nobody has broken is a wall in every way that can be seen.
    pub fn shut(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return true; }
        let i = (y * self.w + x) as usize;
        !self.tiles[i].open() || self.door_at[i] >= 0 && { let d = &self.doors[self.door_at[i] as usize]; d.kind == DoorKind::Crack && d.open == 0. }
    }
    /// How high the roof is at a corner of a cave. What is built there has the say, and the lowest of it.
    pub fn hangs(&self, x: i32, y: i32) -> f32 {
        let (mut sum, mut n, mut level) = (0., 0., f32::MAX);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if self.shut(a, b) { continue; }
            let c = self.ceil[(b * self.w + a) as usize];
            if self.wild(a, b) { (sum, n) = (sum + c, n + 1.); } else { level = level.smaller(c); }
        }
        if level < f32::MAX { level } else { sum / n.larger(1.) }
    }
    /// The lumps of a face of rock: `high` rows, the lowest first, from `low` on, counted from the height of nought. `side`: 0 it looks west,
    /// 1 north, 2 east, 3 south; `ROOF` and `GROUND` lie over and under the tile itself, and their rows go south.
    pub fn rock_face(&self, x: i32, y: i32, side: usize, low: i32, high: i32) -> Vec<Chunk> {
        let i = (y * self.w + x) as usize;
        let l = LUMPS as f32;
        let lies = if side == ROOF { [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| self.hangs(a, b)) } else if self.slopes(i) { self.corners(x, y) } else { [self.ground[i] - if self.tiles[i] == Tile::Water { SUNK } else { 0. }; 4] };
        let water = (-WET_FROM..=WET_FROM).flat_map(|b| (-WET_FROM..=WET_FROM).map(move |a| (x + a, y + b))).filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < self.w && p.1 < self.h).map(|p| (p.1 * self.w + p.0) as usize)
            .filter(|j| self.tiles[*j] == Tile::Water).map(|j| self.ground[j] - SUNK).reduce(Alike::larger);
        // What runs in the ground there sweats out of it.
        let sweats = (self.nature.at(x as f32 + 0.5, y as f32 + 0.5, Bent::Wet) - SWEATS).larger(0.) / (1. - SWEATS);
        let pockets = side == GROUND && self.bore_has_pockets(i);
        let mut mass = if side < ROOF { Mass::new(self, low as f32 / l, (low + high) as f32 / l) }
            else if pockets { Mass::new(self, lies[0] - 1., lies[0]) }
            else { Mass::ground(self, lies) };
        (0..high * LUMPS).map(|k| {
            let (i, j) = (k % LUMPS, k / LUMPS);
            let up = (low + j) as f32 + 0.5;
            let (u, v, w) = match side { 0 => (x * LUMPS, y * LUMPS + i, up), 1 => (x * LUMPS + i, y * LUMPS, up), 2 => ((x + 1) * LUMPS, y * LUMPS + i, up), 3 => (x * LUMPS + i, (y + 1) * LUMPS, up),
                _ => (x * LUMPS + i, y * LUMPS + j, rise(lies, (i as f32 + 0.5) / l, (j as f32 + 0.5) / l) * l) };
            // Sample inside the solid, on the same side of the boundary as a strike.
            let (a, b, z) = (u as f32 / l, v as f32 / l, w / l);
            let half = 0.5 / l;
            let inside = 0.5 / CELLS as f32;
            let mut b = if side == GROUND {
                let rock = if pockets { self.bore_bed(a + half, b + half).unwrap_or(z) } else { z };
                mass.exposed(u, v, rock)
            } else {
                let p = match side {
                    0 => [a + inside, b + half, z], 1 => [a + half, b + inside, z],
                    2 => [a - inside, b + half, z], 3 => [a + half, b - inside, z],
                    _ => [a + half, b + half, z + inside],
                };
                let is = mass.lies(p);
                mass.chunk(u, v, w, is)
            };
            let soaked = water.map_or(0., |z| (1. - (w / l - z) / CLIMBS).clamp(0., 1.));
            b.damp = b.damp.larger((sweats.larger(soaked).clamp(0., 1.) * 15.).round() as u8);
            b
        }).collect()
    }
}

impl Floor {
    // Offset in quarter tiles shared by the dug material and its exposed face.
    fn rock_origin(&self) -> [i32; 3] {
        if let Some(lie) = self.rock_lie {
            return lie.world_of([0.; 3]).map(|v| (v * CELLS as f32) as i32);
        }
        let down = DOWN[(self.depth as usize).clamp(1, DOWN.len()) - 1];
        [(ABOUT[0] - self.start.0 as i32) * CELLS, (ABOUT[1] - self.start.1 as i32) * CELLS, YARD / 16 - down * CELLS]
    }

    pub fn rock_at(&self, x: f32, y: f32, h: f32) -> Stuff {
        let [ax, ay, down] = self.rock_origin();
        let [a, b, z] = rock_cells([x, y, h]);
        self.layers.get_or_init(|| Layers::new(self.seed)).ground_of(a + ax, b + ay, z + down).stuff()
    }

    /// What a box of grains lies in, if none of its geological cells differ.
    pub(crate) fn same_rock(&self, from: [i16; 3], to: [i16; 3]) -> Option<Stuff> {
        let cell = crate::bond::TILE / CELLS;
        let first = from.map(|a| i32::from(a).div_euclid(cell));
        let last = to.map(|a| (i32::from(a) - 1).div_euclid(cell));
        let at = |p: [i32; 3]| {
            let [x, y, z] = p.map(|a| (a as f32 + 0.5) / CELLS as f32);
            self.rock_at(x, y, z)
        };
        let of = at(first);
        for z in first[2]..=last[2] {
            for y in first[1]..=last[1] {
                for x in first[0]..=last[0] {
                    if at([x, y, z]) != of { return None; }
                }
            }
        }
        Some(of)
    }
}

fn rock_cells(p: [f32; 3]) -> [i32; 3] { p.map(|x| (x * CELLS as f32).floor() as i32) }

/// The middle of the geological cell immediately below the surface.
fn below(z: f32) -> f32 { ((z * CELLS as f32).ceil() - 0.5) / CELLS as f32 }
