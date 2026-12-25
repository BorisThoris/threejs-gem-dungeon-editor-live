//! Snow on what lies about loose: a slab that came down, a block out of a wall, a felled trunk. It falls there by the law of the
//! ground once that has come to rest under the open sky, and goes along with it. Where it comes to rest anew some of it has
//! been shaken off, and all of it if another side is up now; what breaks leaves its pieces what lay on them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::lost::Lost;
use crate::roofs::Roof;
use crate::snow::{Flakes, after, whim};
use crate::state::*;
use crate::tuning::{season::BELOW, snow::*, wet::{CELLS, DROP}};
use gem_matter::{Stuff, V};

/// What lies on one of `World::lost`, by its `id`: as deep all over, on so many cells. Where it lay last, and which of its sides was up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Load { pub id: u32, pub cells: u16, pub on: Flakes, at: V, up: V }
crate::pack::pack!(Load { id, cells, on, at, up });
impl Load {
    pub(crate) fn sane(&self) -> bool { self.cells > 0 && self.cells <= MOST && [self.at.0, self.at.1, self.at.2, self.up.0, self.up.1, self.up.2].iter().all(|v| v.is_finite()) }
    /// So much in all, in depths of a cell.
    pub fn much(&self) -> u32 { self.on.deep as u32 * self.cells as u32 }
    /// How much of its depth a jolt takes off: what is packed holds.
    fn loosens(&self) -> u8 { (self.on.deep as f32 * JOLTED * (1. - self.on.packed as f32 / 255.)) as u8 }
}
const MOST: u16 = 400;
/// Whether it moved is asked so often, in steps.
const LOOKS: usize = 8;
/// Which way is up, for the body.
fn up(l: &Lost) -> V { l.shard.as_ref().map_or(V(0., 0., 1.), |s| s.turn.back(V(0., 0., 1.))) }

impl World {
    /// How many cells of snow it has room for. What is smaller than one is under the snow and not on top of it.
    fn load_room(&self, l: &Lost) -> Option<u16> {
        let p = self.lost_patch(l, 1.)?;
        let n = p.long * p.wide * 4. * (CELLS * CELLS) as f32;
        (n >= 0.75).then(|| (n.round() as u16).clamp(1, MOST))
    }
    /// How deep it lies on a loose body, 0 to 1.
    pub fn snow_loose(&self, id: u32) -> f32 { self.snow.loads.iter().find(|l| l.id == id).map_or(0., |l| (l.on.deep as f32 / FULL).smaller(1.)) }
    /// The land has been opened: what lies about has what all has.
    pub(crate) fn loads_lay(&mut self) {
        self.snow.loads.clear();
        let deep = (self.sky.lying * FULL) as u8;
        if deep == 0 { return; }
        for k in 0..self.lost.len() {
            let l = &self.lost[k];
            if !l.rests || !self.sky.over(self.floor.idx(l.at.0, l.at.1)) || self.sky.hearth(l.at.0, l.at.1) > 0.1 { continue; }
            if let Some(cells) = self.load_room(l) { self.snow.loads.push(Load { id: l.id, cells, on: Flakes { deep, ..Default::default() }, at: l.at, up: up(l) }); }
        }
    }
    /// A slab of roof has let go: what lay on it comes down with it. Says what finds no room there.
    pub(crate) fn load_rides(&mut self, k: usize, r: Roof) -> Roof {
        let l = &self.lost[k];
        let Some(cells) = self.load_room(l).map(|n| n.smaller((CELLS * CELLS) as u16)) else { return r };
        let much = r.deep().smaller(cells as u32 * 255);
        let load = Load { id: l.id, cells, on: Flakes { deep: (much / cells as u32) as u8, ..Default::default() }, at: l.at, up: up(l) };
        if load.on.deep == 0 { return r; }
        self.snow.loads.push(load);
        r.less(load.much())
    }
    /// It has broken, and pieces numbered from `first` up to `end` are what it was.
    pub(crate) fn load_breaks(&mut self, id: u32, first: u32, end: u32) {
        let Some(k) = self.snow.loads.iter().position(|l| l.id == id) else { return };
        let mut was = self.snow.loads.swap_remove(k);
        let (mut left, mut cells) = (was.much(), was.cells);
        // What broke it shook it as well.
        was.on.deep -= was.loosens();
        let to: Vec<Load> = self.lost.iter().filter(|l| l.id == id || (first..end).contains(&l.id)).filter_map(|l| self.load_room(l).map(|n| Load { id: l.id, cells: n, at: l.at, up: up(l), ..was })).collect();
        for mut l in to {
            l.cells = l.cells.smaller(cells);
            if l.cells == 0 { break; }
            (cells, left) = (cells - l.cells, left - l.much());
            self.snow.loads.push(l);
        }
        self.snow_spills((was.at.0, was.at.1), 0.5, left);
    }
    /// As `snow_step` goes through all there is; and more often, whether any of it was moved.
    pub(crate) fn loads_step(&mut self, turn: usize, secs: f32) {
        if turn.is_multiple_of(LOOKS) && !self.snow.loads.is_empty() { self.loads_go(); }
        let (round, mut k) = (turn / SHARE, turn % SHARE);
        let falls = self.clouds.shed > 0.;
        if self.snow.loads.is_empty() && !(falls && self.sky.snows()) { return; }
        while k < self.lost.len() {
            let l = &self.lost[k];
            k += SHARE;
            let (x, y) = (l.at.0, l.at.1);
            if !l.rests || l.shard.is_none() || !self.sky.over(self.floor.idx(x, y)) { continue; }
            let own = self.snow.loads.iter().position(|o| o.id == l.id);
            let Some(mut o) = own.map(|n| self.snow.loads[n]).or_else(|| self.load_room(l).map(|cells| Load { id: l.id, cells, on: Flakes::default(), at: l.at, up: up(l) })) else { continue };
            let much = if falls { self.clouds.falls_at(x, y) } else { 0. };
            let (snows, rains) = if self.sky.snows() { (much, 0.) } else { (0., much) };
            let warm = self.sky.warm + self.about(x, y) - self.sky_air(x, y) + BELOW * self.sky.hearth(x, y);
            o.on = after(o.on, warm, snows, rains, 1., secs, whim(o.id as usize, round));
            match (own, o.on.deep == 0 && o.on.wet == 0) {
                (Some(n), true) => { self.snow.loads.swap_remove(n); }
                (Some(n), false) => self.snow.loads[n] = o,
                (None, true) => {}
                (None, false) => self.snow.loads.push(o),
            }
        }
    }
    /// What was moved lets go of some, what is gone of all.
    fn loads_go(&mut self) {
        let mut k = 0;
        while k < self.snow.loads.len() {
            let o = self.snow.loads[k];
            let l = self.lost.iter().find(|l| l.id == o.id);
            let (to, goes) = match l {
                None => (None, o.much()),
                Some(l) if !l.rests => { k += 1; continue; }
                Some(l) => {
                    let (at, now) = (l.at, up(l));
                    let turned = now.dot(o.up) < TURNED;
                    if !turned && (at - o.at).len() < 0.05 && now.dot(o.up) > 0.995 { k += 1; continue; }
                    let off = if turned { o.on.deep } else { o.loosens() };
                    let on = Flakes { deep: o.on.deep - off, ..o.on };
                    ((on.deep > 0).then_some(Load { on, at, up: now, ..o }), off as u32 * o.cells as u32)
                }
            };
            let at = l.map_or(o.at, |l| l.at);
            match to { Some(l) => { self.snow.loads[k] = l; k += 1; } None => { self.snow.loads.swap_remove(k); } }
            self.snow_spills((at.0, at.1), (o.cells as f32).sqrt() * 0.5 / CELLS as f32 + 0.15, goes);
        }
    }
    /// So much comes down round a place. Under the open sky it is snow there; on the floor of a room it goes into what lies there, as ice.
    pub(crate) fn snow_spills(&mut self, at: (f32, f32), r: f32, much: u32) {
        if much == 0 { return; }
        let n = (r * CELLS as f32).ceil() as i32;
        let round = || (-n..=n).flat_map(|b| (-n..=n).map(move |a| (a as f32 / CELLS as f32, b as f32 / CELLS as f32))).filter(|(a, b)| a.hypotenuse(*b) <= r).map(|(a, b)| (at.0 + a, at.1 + b));
        let to: Vec<(f32, f32)> = round().filter(|p| self.floor.tile(p.0, p.1).open()).collect();
        if to.is_empty() { return self.snow_pours(at, much); }
        // A little of it flies, and is the same when it is down.
        let crumbs = (much / 4 / CRUMB as u32).smaller(FLUNG);
        for k in 0..crumbs {
            let (x, y) = to[k as usize % to.len()];
            let (a, b) = (whim(k as usize, 3), whim(k as usize, 5));
            self.free(Grain::dust(x, y, 0.1 + 0.2 * b, ((x - at.0) * 2. + a - 0.5, (y - at.1) * 2. + b - 0.5, 0.6 * a), Stuff::Ice, WHITE));
        }
        let (much, n) = (much - crumbs * CRUMB as u32, to.len() as u32);
        for (k, p) in to.into_iter().enumerate() {
            let k = k as u32;
            let more = much * (k + 1) / n - much * k / n;
            match self.snow.cell_in(p.0, p.1) { Some(c) => self.snow_heaps(&[c], more), None => self.snow_pours(p, more) }
        }
    }
    /// Snow comes to lie in a room, where there is none of its cells: as much ice as a crumb of it is there.
    pub(crate) fn snow_pours(&mut self, at: (f32, f32), much: u32) { if much > 0 { self.pour(Stuff::Ice, at.0, at.1, much as f32 / CRUMB * DROP); } }
}
