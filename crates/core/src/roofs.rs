//! Snow on roofs. The cells of `snow` under a roof are the floor's, so what lies on top has its own: sixteen to a tile, and only
//! for tiles where any lies. It goes by the law of the ground, but for what a roof does to it: a fire in the room thaws it from
//! below, off a steep one it goes all at once, and whatever holds the roof up bears it (`frame`). Where a slab comes down in the
//! open there is a hole to the sky after that, and what lay on it lies on the floor.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::map::*;
use crate::snow::{Flakes, after, whim, whole};
use crate::state::*;
use crate::sum::units;
use crate::tuning::{snow::*, wet::CELLS};
use gem_matter::{GRAIN, Stuff};

const N: usize = (CELLS * CELLS) as usize;
/// One tile of roof with snow on it, or the wet of it: cells row by row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Roof { pub tile: u32, pub on: [Flakes; N] }
crate::pack::pack!(Roof { tile, on });
impl Roof {
    fn bare(&self) -> bool { self.on.iter().all(|f| f.deep == 0 && f.wet == 0) }
    /// How much lies there, in depths of all cells together.
    pub fn deep(&self) -> u32 { self.on.iter().map(|f| f.deep as u32).sum() }
    /// So much more on it, as evenly as there is room for. Says what there was none for.
    fn fill(&mut self, mut much: u32) -> u32 {
        for (k, c) in self.on.iter_mut().enumerate() { let more = (much / (N - k) as u32).smaller(255 - c.deep as u32); (c.deep, much) = (c.deep + more as u8, much - more); }
        much
    }
    /// So much less on it.
    pub(crate) fn less(mut self, much: u32) -> Roof {
        let left = self.deep().saturating_sub(much);
        for f in &mut self.on { f.deep = 0; }
        self.fill(left);
        self
    }
    /// Loose snow is ice with much air in it.
    fn weighs(&self) -> i32 { units(self.on.iter().map(|f| f.deep as f32 / FULL * HIGH * (LOOSE + (1. - LOOSE) * 0.5 * f.packed as f32 / 255.)).sum::<f32>() / N as f32 * Stuff::Ice.weighs() / GRAIN.raised(3)) }
}
/// All of them that have any, by tile.
#[derive(Clone, Default)]
pub struct Roofs { pub all: Vec<Roof>, /// Goes up when any of it is seen to be different.
    pub rev: u32, /// The tiles that have a roof with a sky over it.
    tiles: Vec<u32> }
// `rev` is for whoever draws it, as in `Snow`.
crate::pack::pack!(Roofs { all, tiles } anew { rev: 0 });
impl Roofs {
    pub(crate) fn none(rev: u32) -> Roofs { Roofs { rev, ..Default::default() } }
    pub(crate) fn sane(&self, tiles: usize) -> bool { self.all.iter().all(|r| (r.tile as usize) < tiles) && self.all.is_sorted_by(|a, b| a.tile < b.tile) && self.tiles.iter().all(|t| (*t as usize) < tiles) }
    pub(crate) fn shelters(&mut self, tile: usize) {
        let tile = tile as u32;
        if let Err(k) = self.tiles.binary_search(&tile) { self.tiles.insert(k, tile); }
    }
    pub fn at(&self, tile: usize) -> Option<&Roof> { self.all.binary_search_by_key(&(tile as u32), |r| r.tile).ok().map(|k| &self.all[k]) }
    fn put(&mut self, r: Roof) {
        match (self.all.binary_search_by_key(&r.tile, |r| r.tile), r.bare()) {
            (Ok(k), true) => { self.all.remove(k); }
            (Ok(k), false) if self.all[k] == r => return,
            (Ok(k), false) => self.all[k] = r,
            (Err(_), true) => return,
            (Err(k), false) => self.all.insert(k, r),
        }
        self.rev = self.rev.wrapping_add(1);
    }
}
impl Floor {
    pub(crate) fn mid(&self, tile: usize) -> (f32, f32) { ((tile as i32 % self.w) as f32 + 0.5, (tile as i32 / self.w) as f32 + 0.5) }
    /// How high the outside of what is over a tile is, if there is anything.
    pub(crate) fn outside(&self, i: usize) -> Option<f32> { if !self.tiles[i].open() { Some(self.ceil[i]) } else if self.ceil[i] < crate::land::SKY { Some(self.over[i]) } else { None } }
    /// How steep the top over a tile is, in tiles down for one along, and which way down. What stands level beside a drop is level.
    pub fn pitch(&self, i: usize) -> (f32, (i32, i32)) {
        let w = self.w as usize;
        let (Some(own), true) = (self.outside(i), i > w && i + w < self.tiles.len()) else { return (0., (0, 0)) };
        let along = |a: usize, b: usize| match (self.outside(a), self.outside(b)) { (Some(a), Some(b)) => (a - b) * 0.5, (Some(a), None) => a - own, (None, Some(b)) => own - b, _ => 0. };
        let (x, y) = (along(i - 1, i + 1), along(i - w, i + w));
        // A step on one side only is a step.
        let (x, y) = (if (self.outside(i - 1) == Some(own)) || (self.outside(i + 1) == Some(own)) { 0. } else { x }, if (self.outside(i - w) == Some(own)) || (self.outside(i + w) == Some(own)) { 0. } else { y });
        if x.abs() >= y.abs() { (x.abs(), (x.signum() as i32, 0)) } else { (y.abs(), (0, y.signum() as i32)) }
    }
}

impl World {
    /// What lies on the roof over a tile, 0 to 1 on the whole of it.
    pub fn roof_snow(&self, tile: usize) -> f32 { self.snow.roofs.at(tile).map_or(0., |r| r.deep() as f32 / FULL / N as f32) }
    /// Laid as deep as on the ground, cell by cell, but where somebody has it warm.
    pub(crate) fn roofs_lay(&mut self) {
        let f = &self.floor;
        let tiles: Vec<u32> = if !self.sky.on { vec![] } else { (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && f.ceil[*i] < crate::land::SKY).map(|i| i as u32).collect() };
        self.snow.roofs = Roofs { tiles, rev: self.snow.roofs.rev.wrapping_add(1), ..Default::default() };
        if self.sky.lying <= 0. { return; }
        for tile in self.snow.roofs.tiles.clone() {
            if self.sky.warm + self.through(tile as usize) > THAWS_ROOF { continue; }
            let on = std::array::from_fn(|k| { let c = tile as usize * N + k; Flakes { deep: whole(self.sky.lying * FULL * (0.75 + 0.5 * whim(c, 0)), 0.5), wet: 0, packed: 0 } });
            self.snow.roofs.put(Roof { tile, on });
            self.roof_bears(tile as usize);
        }
    }
    /// How much warmer a roof is than the air over it, for what burns under it.
    fn through(&self, tile: usize) -> f32 {
        let (x, y) = self.floor.mid(tile);
        (self.about(x, y) - self.sky_air(x, y)) * THROUGH
    }
    /// The frame is told what lies there, and knows itself whether that is worth a word.
    fn roof_bears(&mut self, tile: usize) {
        let on = self.snow.roofs.at(tile).map_or(0, Roof::weighs);
        self.roof_laden(tile, crate::frame::Lies::Snow, on);
    }
    fn roof_is(&mut self, r: Roof) {
        self.snow.roofs.put(r);
        self.roof_bears(r.tile as usize);
    }
    /// As `snow_step` goes through the cells of the ground: each tile once a turn.
    pub(crate) fn roofs_step(&mut self, turn: usize, secs: f32) {
        let (round, mut k) = (turn / SHARE, turn % SHARE);
        let (shed, snows) = (self.clouds.shed > 0., self.sky.snows());
        while k < self.snow.roofs.tiles.len() {
            let tile = self.snow.roofs.tiles[k];
            k += SHARE;
            let was = self.snow.roofs.at(tile as usize).copied();
            if was.is_none() && !(shed && snows) { continue; }
            let (x, y) = self.floor.mid(tile as usize);
            let much = if shed { self.clouds.falls_at(x, y) } else { 0. };
            let (falls, rains) = if snows { (much, 0.) } else { (0., much) };
            let warm = self.sky.warm + self.through(tile as usize);
            let mut r = was.unwrap_or(Roof { tile, on: [Flakes::default(); N] });
            for (c, f) in r.on.iter_mut().enumerate() { let c = tile as usize * N + c; *f = after(*f, warm, falls, rains, 0.75 + 0.5 * whim(c, 0), secs, whim(c, round)); }
            self.roof_is(r);
            self.roof_slides(tile as usize);
        }
    }
    /// Off a steep roof it goes in one, as soon as there is enough of it, and sooner when it is wet below. It takes along what lies on
    /// its way down.
    fn roof_slides(&mut self, tile: usize) {
        let Some(r) = self.snow.roofs.at(tile).copied() else { return };
        // What grew over a roof holds it as any hill does.
        if self.floor.soil.get(tile) != Some(&crate::land::Soil::Built) { return; }
        let (steep, (dx, dy)) = self.floor.pitch(tile);
        let (deep, wet) = (r.deep() as f32 / N as f32, r.on.iter().map(|f| f.wet as f32).sum::<f32>() / 255. / N as f32);
        if steep < STEEP || deep < SLIDES * (1. - 0.7 * wet) * STEEP / steep { return; }
        let from = self.floor.outside(tile).unwrap_or(0.);
        let (mut much, mut at) = (0, tile);
        while let Some(r) = self.snow.roofs.at(at).copied().filter(|_| at == tile || self.floor.pitch(at).0 >= STEEP) {
            much += r.deep();
            self.roof_is(Roof { on: r.on.map(|f| Flakes { deep: 0, ..f }), ..r });
            at = (at as i32 + dy * self.floor.w + dx) as usize;
        }
        let over = self.roof_drops(at, much, from, (dx, dy));
        // What finds no room down there stays up.
        if over > 0 { let mut r = self.snow.roofs.at(tile).copied().unwrap_or(r); r.fill(over); self.roof_is(r); }
        let (x, y) = self.floor.mid(at);
        self.noise(x, y, crate::tuning::noise::HIT, false);
    }
    /// So much comes down on a tile from that high: on the roof there, on top of the wall, or on the ground. What has no room there
    /// goes on the way it went.
    fn roof_drops(&mut self, mut tile: usize, mut much: u32, from: f32, way: (i32, i32)) -> u32 {
        for _ in 0..REACHES {
            let f = &self.floor;
            if much == 0 || tile >= f.tiles.len() { break; }
            let came = much;
            if f.tiles[tile].open() && f.ceil[tile] < crate::land::SKY {
                let mut r = self.snow.roofs.at(tile).copied().unwrap_or(Roof { tile: tile as u32, on: [Flakes::default(); N] });
                much = r.fill(much);
                self.roof_is(r);
            } else {
                let (tx, ty) = ((tile as i32 % f.w) as f32, (tile as i32 / f.w) as f32);
                let under: Vec<usize> = (0..CELLS * CELLS).filter_map(|k| self.snow.cell_in(tx + ((k % CELLS) as f32 + 0.5) / CELLS as f32, ty + ((k / CELLS) as f32 + 0.5) / CELLS as f32)).collect();
                // Most of it is one lump that lies where it falls; the rest is thrown about by that.
                let (open, high) = (f.tiles[tile].open(), from - f.ground[tile]);
                let crumbs = if open && !under.is_empty() { (much / 4 / CRUMB as u32).smaller(FLUNG) } else { 0 };
                for k in 0..crumbs {
                    let c = under[k as usize % under.len()];
                    let ((cx, cy), a, b) = (self.pools.spot(c as u32), whim(c, k as usize), whim(c, k as usize + 977));
                    self.free(Grain::dust(cx, cy, high * (0.3 + 0.7 * b), (way.0 as f32 * (0.5 + a), way.1 as f32 * (0.5 + b), 0.), Stuff::Ice, WHITE));
                }
                much -= crumbs * CRUMB as u32;
                for (k, c) in under.iter().enumerate() { much -= self.snow.takes(*c, much / (under.len() - k) as u32); }
                if open { self.snow_buries(tile, came - much); }
            }
            // Straight down it can only lie there.
            if way == (0, 0) { break; }
            tile = (tile as i32 + way.1 * self.floor.w + way.0).max(0) as usize;
        }
        much
    }
    /// The roof over a tile has come down. In the open that is a hole to the sky, and the snow on it is on the floor.
    pub(crate) fn roof_opens(&mut self, tile: usize) {
        // Under a hill there is more hill over it.
        if !self.sky.on || self.sky.over(tile) || self.floor.soil.get(tile) != Some(&crate::land::Soil::Built) { return; }
        let from = self.floor.outside(tile).unwrap_or(0.);
        self.floor.ceil[tile] = crate::land::SKY;
        self.floor.over[tile] = 0.;
        self.floor.opened.push(tile);
        self.sky.opens(tile);
        self.snow.opens(tile, self.floor.w);
        self.snow.roofs.tiles.retain(|t| *t as usize != tile);
        for i in 0..self.floor.things.len() { let t = &self.floor.things[i]; if !t.gone && self.floor.idx(t.x, t.y) == tile { self.snow_bared(i); } }
        let Some(r) = self.snow.roofs.at(tile).copied() else { return };
        self.snow.roofs.put(Roof { on: [Flakes::default(); N], ..r });
        let over = self.roof_drops(tile, r.deep(), from, (0, 0));
        self.snow_pours(self.floor.mid(tile), over);
    }
    /// A bay lets go, and the slab it was is the `k`th of what is loose. As much as that holds rides down on it.
    pub(crate) fn roof_rides(&mut self, tile: usize, k: usize) {
        if self.floor.soil.get(tile) != Some(&crate::land::Soil::Built) { return; }
        let Some(r) = self.snow.roofs.at(tile).copied() else { return };
        let left = self.load_rides(k, r);
        self.roof_is(left);
    }
}
