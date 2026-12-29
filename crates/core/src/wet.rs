//! What runs and where it lies. Pools stand in cells a quarter of a tile across, one stuff to a cell, and only cells with
//! something in them exist. What a stuff does on the floor, and what comes of two meeting, is written in the bank
//! (`gem_matter::bank`); this only brings them together.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Grain, Mind};
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::heat::{BAKED_COOLS, BURSTS, BURST_STEAMS, FIRE_FADES};
use crate::tuning::wet::*;
use crate::flow::Why;
use crate::sands::{holds, whole};
use crate::tuning::heaps::{HEAPS_MAX, TALL};
use gem_matter::{Meet, Stuff, bank::{AIR, ALIGHT, degrees, rests, sears, stands_up}};
pub use gem_matter::laws::{douses, smothers};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { /// Which cell: `y * width + x`, in cells.
    pub at: u32, pub stuff: Stuff, /// 0..1, never more than the stuff `stands`. What heaps goes on up, to `heaps::TALL`, and is counted in whole `heaps::UNITS`.
    pub deep: f32, /// Degrees. It is only followed for what freezes or melts.
    pub warm: f32, /// What it lies on, if that runs too, and how deep that is. See `flow`.
    pub under: Option<(Stuff, f32)>, /// How much water there is in it, if it heaps, in full cells. See `sands`.
    pub wet: f32, /// How much is heaped beneath it, of other stuffs. See `piles`.
    pub on: f32 }
crate::pack::pack!(Cell { at, stuff, deep, warm, under, wet, on });

#[derive(Clone, Default)]
pub struct Pools { /// Cells across and down.
    pub w: i32, pub h: i32, /// First all that run, and behind those all that heap: a round of the ones costs nothing for the others.
    pub cells: Vec<Cell>, /// Goes up whenever a cell comes, goes or changes stuff, for whoever draws them.
    pub rev: u32,
    /// One more than the place in `cells`; 0 where it is dry.
    of: Vec<u16>, pub(crate) next: usize, /// How many run, and whose turn it is among those that heap.
    pub(crate) runs: usize, pub(crate) dries: usize, /// Where water wells up out of the ground, and how much in a second, in full cells.
    pub(crate) wells: Vec<(u32, f32)>, /// What is heaped beneath the top of a cell.
    pub(crate) piles: std::collections::BTreeMap<u32, Vec<crate::piles::Layer>>, /// Which way it runs, and what of it is on its way.
    pub(crate) run: crate::flow::Run }
// `rev` is for whoever draws them, and begins again; `of` says the same as `cells`, and `lie_again` writes it.
crate::pack::pack!(Pools { w, h, cells, next, dries, wells, piles, run } anew { rev: 0, of: vec![], runs: 0 });
impl Pools {
    /// What lies in a cell.
    pub(crate) fn stuff_in(&self, at: u32) -> Option<Stuff> { self.place(at).map(|i| self.cells[i].stuff) }
    pub(crate) fn dry(f: &Floor, rev: u32) -> Pools { let (w, h) = (f.w * CELLS, f.h * CELLS); Pools { w, h, cells: vec![], rev: rev + 1, of: vec![0; (w * h) as usize], next: 0, runs: 0, dries: 0, wells: vec![], piles: Default::default(), run: Default::default() } }
    pub(crate) fn cell(&self, x: f32, y: f32) -> u32 { let c = |v: f32, n: i32| ((v * CELLS as f32) as i32).clamp(0, n - 1); (c(y, self.h) * self.w + c(x, self.w)) as u32 }
    /// The middle of a cell, in the world.
    pub fn spot(&self, at: u32) -> (f32, f32) { let k = 1. / CELLS as f32; (((at as i32 % self.w) as f32 + 0.5) * k, ((at as i32 / self.w) as f32 + 0.5) * k) }
    pub(crate) fn place(&self, at: u32) -> Option<usize> { (*self.of.get(at as usize)? as usize).checked_sub(1) }
    /// What lies at a point, and how deep.
    pub fn at(&self, x: f32, y: f32) -> Option<(Stuff, f32)> { if self.cells.is_empty() { return None; } self.place(self.cell(x, y)).map(|i| (self.cells[i].stuff, self.cells[i].deep)) }
    /// How deep what `is` says yes to lies at a point, if nothing keeps the air from it.
    pub(crate) fn bare_at(&self, x: f32, y: f32, is: impl Fn(Stuff) -> bool) -> f32 { if self.cells.is_empty() { return 0.; } self.place(self.cell(x, y)).and_then(|i| self.cells[i].bare(&is)).map_or(0., |b| b.1) }
    /// How much of what `is` says lies on a tile: 1 is one cell, full.
    pub fn on(&self, tx: i32, ty: i32, is: impl Fn(Stuff) -> bool) -> f32 { self.tile(tx, ty).filter_map(|c| self.place(c)).filter_map(|i| self.cells[i].bare(&is)).map(|b| b.1).sum() }
    pub(crate) fn tile(&self, tx: i32, ty: i32) -> impl Iterator<Item = u32> + use<> { let (w, h) = (self.w, self.h); (0..CELLS * CELLS).map(move |k| (tx * CELLS + k % CELLS, ty * CELLS + k / CELLS)).filter(move |c| c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h).map(move |c| (c.1 * w + c.0) as u32) }
    pub(crate) fn put(&mut self, at: u32, stuff: Stuff, deep: f32) -> bool {
        let warm = stuff.row().warmth.comes;
        if let Some(i) = self.place(at) { let c = &mut self.cells[i]; *c = Cell { at, stuff, deep, warm: if c.stuff == stuff { c.warm } else { warm }, under: c.under, wet: c.wet, on: c.on }; self.spills(i); self.sorted(i); }
        else if self.room(stuff) { self.cells.push(Cell { at, stuff, deep, warm, under: None, wet: 0., on: 0. }); let i = self.cells.len() - 1; self.of[at as usize] = i as u16 + 1; self.sorted(i); }
        else { return false; }
        self.rev += 1;
        self.wake(at);
        true
    }
    /// Whether one more cell may have some of it.
    pub(crate) fn room(&self, s: Stuff) -> bool { if rests(s).is_some() { self.cells.len() - self.runs < HEAPS_MAX } else { self.runs < POOLS_MAX } }
    /// Two of them change places in the list.
    fn swap(&mut self, a: usize, b: usize) { if a != b { self.cells.swap(a, b); for i in [a, b] { self.of[self.cells[i].at as usize] = i as u16 + 1; } } }
    /// It comes among those that do as it does.
    fn sorted(&mut self, i: usize) {
        let heaps = rests(self.cells[i].stuff).is_some();
        if heaps && i < self.runs { self.runs -= 1; self.swap(i, self.runs); } else if !heaps && i >= self.runs { self.swap(i, self.runs); self.runs += 1; }
    }
    /// So much of it lies in this cell, and so warm. For the lab: nothing runs, and nothing meets.
    pub(crate) fn lay(&mut self, at: u32, stuff: Stuff, deep: f32, warm: f32) {
        let Some(f) = stuff.row().flow else { return };
        let was = self.place(at).map(|i| (self.cells[i].stuff, self.cells[i].deep));
        let most = if rests(stuff).is_some() { whole(deep.smaller(TALL)) } else { deep.smaller(f.stands) };
        if deep > 0. && self.put(at, stuff, most) && let Some(i) = self.place(at) {
            self.cells[i].warm = warm;
            self.run.came(stuff, most);
            if let Some((s, d)) = was { self.run.went(s, d, Why::Broken); }
        }
    }
    /// The same under what lies there. For the lab.
    pub(crate) fn lay_under(&mut self, at: u32, stuff: Stuff, deep: f32) {
        let Some(f) = stuff.row().flow else { return };
        let Some(c) = self.place(at).map(|i| &mut self.cells[i]).filter(|c| c.under.is_none() && c.stuff != stuff && deep > 0.) else { return };
        c.under = Some((stuff, deep.smaller(f.stands)));
        self.run.came(stuff, deep.smaller(f.stands));
    }
    /// What is on top there is gone, and what it lay on is there instead.
    pub(crate) fn take(&mut self, i: usize) -> Cell {
        let c = self.cells[i];
        if let Some((stuff, deep)) = c.under { self.cells[i] = Cell { at: c.at, stuff, deep, warm: stuff.row().warmth.comes, under: None, wet: 0., on: 0. }; self.dried_up(c.wet); self.sorted(i); self.rev += 1; return c; }
        if self.uncovers(i) { self.dried_up(c.wet); self.sorted(i); self.rev += 1; self.wake(c.at); return c; }
        // The last that runs comes into its place, and the last of all into that one's.
        let i = if i < self.runs { self.runs -= 1; self.swap(i, self.runs); self.runs } else { i };
        self.cells.swap_remove(i);
        self.of[c.at as usize] = 0;
        if let Some(m) = self.cells.get(i) { self.of[m.at as usize] = i as u16 + 1; }
        self.dried_up(c.wet);
        self.rev += 1;
        c
    }
    /// What is on top there is something else from now on, so much of it and so warm. The water in it went when it grew hot.
    pub(crate) fn turned(&mut self, i: usize, into: Stuff, deep: f32, warm: f32) {
        let deep = if rests(into).is_some() { whole(deep) } else { deep };
        let c = self.cells[i];
        self.cells[i] = Cell { stuff: into, deep, warm, wet: 0., ..c };
        self.dried_up(c.wet);
        self.sorted(i);
        self.rev += 1;
        self.run.went(c.stuff, c.deep, Why::Turned);
        self.run.came(into, deep);
    }
    /// The water in what is gone is gone too.
    fn dried_up(&mut self, wet: f32) { if wet > 0. { self.run.went(Stuff::Water, wet, Why::Broken); } }
    /// How warm what lies at a point is.
    pub fn warmth(&self, x: f32, y: f32) -> Option<f32> { self.place(self.cell(x, y)).map(|i| self.cells[i].warm) }
    /// The same for a cell every time.
    pub(crate) fn whim(&self, x: f32, y: f32) -> f32 { whim(self.cell(x, y)) }
    /// What lies in a cell comes some way towards so many degrees, and turns if that is cold or hot enough. Says into what.
    fn drift(&mut self, i: usize, to: f32, k: f32) -> Option<Stuff> {
        let c = &mut self.cells[i];
        let w = &c.stuff.row().warmth;
        c.warm += (to - c.warm) * k;
        let turns = w.melts.filter(|m| c.warm > m.0).or(w.freezes.filter(|m| c.warm < m.0));
        if let Some((_, into)) = turns { let (was, deep) = (c.stuff, c.deep); c.stuff = into; self.rev += 1; self.run.went(was, deep, Why::Turned); self.run.came(into, deep); }
        turns.map(|t| t.1)
    }
    /// So many degrees more. It turns when it is next looked at.
    pub(crate) fn warm(&mut self, x: f32, y: f32, by: f32) { if let Some(i) = self.place(self.cell(x, y)) { self.cells[i].warm += by; } }
    /// Ice over water that has no bottom: it came out of that, and goes back into it.
    pub(crate) fn skin_over(&mut self, x: f32, y: f32, ice: Stuff) -> bool { let (at, deep) = (self.cell(x, y), ice.row().flow.map_or(0.1, |f| f.stands)); let done = self.put(at, ice, deep); if done { self.run.came(ice, deep); } done }
    /// So much less in a cell. Says what of.
    pub(crate) fn lift(&mut self, at: u32, much: f32) -> Stuff {
        let i = self.place(at).expect("somebody has just seen it");
        let s = self.cells[i].stuff;
        let (much, least) = if rests(s).is_some() { (whole(much), 0.) } else { (much, 1e-4) };
        self.cells[i].deep -= much;
        self.run.went(s, much, Why::Broken);
        if self.cells[i].deep <= least { self.take(i); } else { self.spills(i); }
        s
    }
    /// Where some of a heap was taken, what is left holds no more water than it can: the rest went with it.
    pub(crate) fn spills(&mut self, i: usize) {
        let c = &mut self.cells[i];
        let over = c.wet - holds(c);
        if c.wet > 0. && over > 1e-5 { c.wet -= over; self.dried_up(over); }
    }
    /// Takes up to `n` of what `is` says off a tile; says how much there was to take.
    pub(crate) fn drain(&mut self, tx: i32, ty: i32, n: f32, is: impl Fn(Stuff) -> bool) -> f32 { self.drain_by(tx, ty, n, |c| c.bare(&is)) }
    /// The same, whatever lies over it: heat goes down through a film of oil.
    pub(crate) fn drain_under(&mut self, tx: i32, ty: i32, n: f32, of: Stuff) -> f32 {
        self.drain_by(tx, ty, n, |c| if c.stuff == of { Some((of, c.deep, false)) } else { c.under.filter(|u| u.0 == of).map(|u| (of, u.1, true)) })
    }
    fn drain_by(&mut self, tx: i32, ty: i32, n: f32, which: impl Fn(&Cell) -> Option<(Stuff, f32, bool)>) -> f32 {
        let mut left = n;
        for at in self.tile(tx, ty) {
            let Some((s, deep, below)) = self.place(at).and_then(|i| which(&self.cells[i])) else { continue };
            self.run.went(s, deep.smaller(left), Why::Used);
            if deep > left { self.draw(at, below, left); return n; }
            self.draw(at, below, deep);
            left -= deep;
        }
        n - left
    }
    /// Where every cell is, out of the cells. None when two are in one place, or one is nowhere.
    pub(crate) fn lie_again(&mut self, f: &Floor) -> Option<()> {
        if (self.w, self.h) != (f.w * CELLS, f.h * CELLS) { return None; }
        self.runs = self.cells.iter().take_while(|c| rests(c.stuff).is_none()).count();
        if self.runs > POOLS_MAX || self.cells.len() - self.runs > HEAPS_MAX || self.cells[self.runs..].iter().any(|c| rests(c.stuff).is_none()) { return None; }
        self.of = vec![0; (self.w * self.h) as usize];
        if self.wells.iter().any(|l| l.0 as usize >= self.of.len() || !(l.1 >= 0. && l.1 < 1e6)) { return None; }
        for (i, c) in self.cells.iter().enumerate() { let to = self.of.get_mut(c.at as usize).filter(|n| **n == 0)?; *to = i as u16 + 1; }
        self.piles_audit().ok()?;
        self.run.again(self.of.len(), f)
    }
    /// Whether its own books agree with each other.
    pub(crate) fn audit(&self) -> Result<(), String> {
        for (i, c) in self.cells.iter().enumerate() {
            let most = if stands_up(c.stuff) { TALL } else { c.stuff.row().flow.map_or(1., |f| f.stands) };
            if rests(c.stuff).is_some() != (i >= self.runs) || c.wet != 0. && !(c.wet > 0. && c.wet <= holds(c) * 1.001 + 1e-4) { return Err(format!("pool {i} is on the wrong side of {}, or too wet: {c:?}", self.runs)); }
            if self.place(c.at) != Some(i) { return Err(format!("pool {i} is not where it says: {c:?}")); }
            if !(c.deep > 0. && c.on + c.deep <= most + 1e-4) { return Err(format!("pool {i} is {c:?}, and {:?} stands {most}", c.stuff)); }
        }
        self.piles_audit()?;
        for c in &self.cells { if let Some((s, deep)) = c.under && (s == c.stuff || !(deep > 0. && s.row().flow.is_some_and(|f| deep <= f.stands + 1e-4))) { return Err(format!("under a pool: {c:?}")); } }
        let n = self.of.iter().filter(|n| **n > 0).count();
        if n != self.cells.len() { return Err(format!("{} pools, {n} of them on the map", self.cells.len())); }
        Ok(())
    }
}

/// One is the other, frozen.
pub(crate) fn kin(a: Stuff, b: Stuff) -> bool { [(a, b), (b, a)].iter().any(|(a, b)| a.row().warmth.melts.is_some_and(|m| m.1 == *b)) }

/// The same for a cell every time: edges of pools are ragged, and always the same way.
pub fn whim(at: u32) -> f32 { (at.wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }

impl World {
    /// Lets `much` (1: one cell, full) of a stuff go at a point. It fills what is nearest and goes on from there. What finds no
    /// room anywhere is not there; the books say how much that was, and what standing water took.
    pub(crate) fn pour(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) { self.pour_to(stuff, x, y, much, TALL); }
    /// The same, and what heaps is nowhere higher than `most` by it.
    pub(crate) fn pour_to(&mut self, stuff: Stuff, x: f32, y: f32, much: f32, most: f32) {
        if self.floor.courtyard_ward(x, y) { return; }
        let much = if rests(stuff).is_some() { whole(much) } else { much };
        self.pools.run.came(stuff, much);
        let much = if stuff == Stuff::Water { much - self.sand_drinks(self.pools.cell(x, y), much) } else { much };
        let left = self.flow_lays(stuff, x, y, much, f32::MAX, most);
        self.pools.run.went(stuff, left, if self.floor.tile(x, y) == Tile::Water { Why::Sunk } else { Why::Lost });
    }
    /// Something hot and something wet were in one place. What is left is a few hard crumbs, and steam.
    pub(crate) fn set_hard(&mut self, at: u32, into: Stuff) {
        if into == Stuff::Stone { self.caldera_sets(at); }
        let (x, y) = self.pools.spot(at);
        for k in 0..3 { let a = whim(at + k) * std::f32::consts::TAU; self.free(Grain::dust(x, y, 0.05, (a.cosine() * 0.6, a.sine() * 0.6, 1.4), into, [64, 58, 60])); }
        self.steam(x, y);
    }
    /// Hisses, but not for every cell of a pool.
    pub(crate) fn steam(&mut self, x: f32, y: f32) { if self.time >= self.sim.hiss_at { self.sim.hiss_at = self.time + 0.12; self.emit(Ev::Quench, x, y, 1.); self.noise(x, y, 6., true); } }

    pub(crate) fn wet_step(&mut self) {
        if self.pools.cells.is_empty() && self.pools.wells.is_empty() { return; }
        // A sixteenth of them a step: they dry slowly, and that is all most of them do.
        let n = self.pools.runs.div_ceil(16);
        for _ in 0..n {
            if self.pools.runs == 0 { break; }
            let i = self.pools.next % self.pools.runs;
            self.pools.next = i + 1;
            let c = self.pools.cells[i];
            let secs = self.pools.runs as f32 / n as f32 * DT;
            // What is hard only ever grows warm.
            let Some(flow) = c.stuff.row().flow else { self.bakes(i, secs); continue };
            if !self.floor.made.is_empty() || !self.secrets.scenes.is_empty() { let (x, y) = self.pools.spot(c.at); if self.kept(x, y) { continue; } }
            // What lies on something else dries as what is left of it: a film on water lasts.
            let deep = if c.under.is_none() { c.deep - secs * flow.stands / flow.lasts } else { let d = c.deep * (1. - (secs / flow.lasts).smaller(1.)); if d < 0.005 { 0. } else { d } };
            self.pools.run.went(c.stuff, c.deep - deep.larger(0.), Why::Dried);
            if deep <= 0. { self.pools.take(i); continue; }
            self.pools.cells[i].deep = deep;
            // Ice over water may be gone after this, and another cell in its place.
            if c.stuff.row().warmth.bakes.is_some() { self.bakes(i, secs); } else { self.thaw(i, secs); }
            if let Some(i) = self.pools.place(c.at) { self.slakes(i, secs); }
            self.pools.wake(c.at);
            if sears(c.stuff) { let (x, y) = self.pools.spot(c.at); self.ignite_by(x, y, 0., crate::blame::Spark::Slag); }
        }
        self.sands_dry();
        // Water puts out what burns beside it, and what lies in heaps what it lies on.
        for i in 0..self.fires.len() {
            let f = self.fires[i];
            if f.fuel > 0. && self.pools.on(f.x, f.y, smothers) >= SMOTHERS {
                self.came_to_fire(Meet::Smother, f.x, f.y);
                (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
                self.sim.doused.push((f.x, f.y));
                continue;
            }
            if f.fuel <= 0. || self.pools.on(f.x, f.y, douses) < QUENCHES { continue; }
            self.came_to_fire(Meet::Quench, f.x, f.y);
            let went = self.pools.drain(f.x, f.y, QUENCHES, douses);
            self.gas_steam(f.x as f32 + 0.5, f.y as f32 + 0.5, went);
            (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
            self.sim.doused.push((f.x, f.y));
            self.steam(f.x as f32 + 0.5, f.y as f32 + 0.5);
        }
    }
    /// What freezes or melts goes the way of the air about it, or of a fire.
    fn thaw(&mut self, i: usize, secs: f32) {
        let c = self.pools.cells[i];
        let w = c.stuff.row().warmth;
        if w.melts.is_none() && w.freezes.is_none() { return; }
        let (x, y) = self.pools.spot(c.at);
        let air = self.sky_air(x, y);
        if w.melts.is_none() && c.warm >= AIR - 0.5 && air >= AIR - 0.5 { return; }
        let to = if w.melts.is_some() { self.about(x, y) } else { air };
        self.turns(i, to, (w.takes * secs).smaller(1.));
        // By a fire, and not only because the air is warmer than ice.
        if to > air + 1. && !self.pools.at(x, y).is_some_and(|p| p.0 == c.stuff) { self.came(c.stuff, Stuff::Ember, x, y); }
    }
    /// What a cell of the floor has from the fires beside it and from what glows against it, in degrees.
    fn fired(&self, at: u32) -> f32 {
        let (x, y) = self.pools.spot(at);
        let off = |t: i32, p: f32| (t as f32 - p).larger(p - t as f32 - 1.).larger(0.);
        let fires = self.fires.iter().filter(|f| f.heat > 0.35).map(|f| degrees(ALIGHT) + self.fierce_on(f.x, f.y) - off(f.x, x).hypotenuse(off(f.y, y)) * FIRE_FADES);
        let glows = (0..4).filter_map(|d| self.pools.place(self.pools.beside(at, d)?)).map(|i| self.pools.cells[i].stuff).filter(|s| sears(*s)).map(|s| s.row().warmth.comes);
        fires.chain(glows).fold(self.sky_air(x, y), Alike::larger)
    }
    /// By how much a fire on a tile is hotter for what it eats there.
    fn fierce_on(&self, tx: i32, ty: i32) -> f32 { self.pools.tile(tx, ty).filter_map(|c| self.pools.place(c)).map(|i| gem_matter::bank::fierce(self.pools.cells[i].stuff)).fold(0., Alike::larger) }
    /// What bakes grows hot beside a fire, as slowly as its row says, and in the end it is that instead. While water is in it, it
    /// grows no hotter than water does, and there it bursts.
    pub(crate) fn bakes(&mut self, i: usize, secs: f32) {
        let c = self.pools.cells[i];
        let Some((at, long, into)) = c.stuff.row().warmth.bakes else { return };
        let (to, by) = (self.fired(c.at), (at - AIR) / long * secs);
        if to <= AIR + 1. && c.warm <= AIR + 1. { return; }
        let boils = Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX);
        if to > boils && c.warm >= boils - by && c.warm < at && (c.wet > 0. || self.heap_soaked(c.at)) {
            // What is loose is blown about by it, and what is hard only waits until it is dry.
            if gem_matter::bank::rests(c.stuff).is_some() { self.bursts(c.at); }
            return;
        }
        let warm = c.warm + (to - c.warm).clamp(-by * BAKED_COOLS, by);
        self.pools.cells[i].warm = warm;
        if warm < at { return; }
        self.pools.turned(i, into, c.deep, warm);
        let (x, y) = self.pools.spot(c.at);
        self.codex_saw(c.stuff, crate::codex::Trait::Bakes, x, y);
    }
    /// Steam goes out of a cell and takes some of it along: that flies as grains, and lies again as what it was.
    fn bursts(&mut self, at: u32) {
        let (x, y) = self.pools.spot(at);
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return };
        let n = ((c.deep / DROP) as u32).smaller(BURSTS);
        if let Some(i) = self.pools.place(at) { self.pools.cells[i].warm = AIR; }
        let rgb = c.stuff.rgb().unwrap_or([200; 3]);
        self.pools.lift(at, n as f32 * DROP);
        for k in 0..n {
            let (a, v) = (whim(at + k) * std::f32::consts::TAU, whim(at ^ (k + 1) << 8));
            self.free(Grain::dust(x, y, crate::piles::high(&c) + 0.05, (a.cosine() * (0.5 + v), a.sine() * (0.5 + v), 1.4 + 1.4 * v), c.stuff, rgb));
        }
        let went = self.pools.drain(x as i32, y as i32, BURST_STEAMS, gem_matter::damp::wets);
        self.gas_steam(x, y, went);
        self.steam(x, y);
    }
    /// The one way anything on the floor grows warmer or colder. Says whether it has frozen.
    fn turns(&mut self, i: usize, to: f32, k: f32) -> bool {
        let was = self.pools.cells[i].stuff;
        let Some(into) = self.pools.drift(i, to, k) else { return false };
        let ice = into.row().warmth.melts.is_some();
        // A skin over standing water is that water again.
        let (x, y) = self.pools.spot(self.pools.cells[i].at);
        self.codex_saw(was, if ice { crate::codex::Trait::Freezes } else { crate::codex::Trait::Melts }, x, y);
        if !ice && self.watery(x, y) { let c = self.pools.take(i); self.pools.run.went(c.stuff, c.deep, Why::Sunk); }
        ice
    }
    pub(crate) fn chill(&mut self, x: f32, y: f32, to: f32, k: f32) -> bool { self.pools.place(self.pools.cell(x, y)).is_some_and(|i| self.turns(i, to, k)) }
    /// Where a charge that comes down here would run: through every pool that touches this one and will carry it. The first cell
    /// of them, and all.
    pub(crate) fn charged(&self, x: f32, y: f32) -> Option<(u32, std::collections::BTreeSet<u32>)> {
        if self.pools.w == 0 || self.floor.courtyard_ward(x, y) { return None; }
        let (w, h) = (self.pools.w, self.pools.h);
        let strips: Vec<_> = self.floor.made.iter().filter_map(|m| self.floor.strip(m.room)).collect();
        let wet = |c: u32| strips.iter().any(|s| s.iron(c, w)) || match self.pools.place(c) { Some(i) => self.pools.cells[i].carries(), None => { let p = self.pools.spot(c); self.wades(p.0, p.1) } };
        let from = self.pools.cell(x, y);
        // It does not have to come down on the very cell.
        let near = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).map(|(a, b)| ((from as i32 % w + a).clamp(0, w - 1) + (from as i32 / w + b).clamp(0, h - 1) * w) as u32).find(|c| wet(*c));
        let first = near?;
        let mut lit = std::collections::BTreeSet::from([first]);
        let mut edge = vec![first];
        while let Some(at) = edge.pop() {
            if lit.len() >= POOLS_MAX { break; }
            let (cx, cy) = (at as i32 % w, at as i32 / w);
            for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                if nx < 0 || ny < 0 || nx >= w || ny >= h { continue; }
                let n = (ny * w + nx) as u32;
                if !lit.contains(&n) && wet(n) { lit.insert(n); edge.push(n); }
            }
        }
        Some((first, lit))
    }
    /// A charge comes down here, and goes through whoever is where it runs, whoever that is.
    pub(crate) fn arc(&mut self, x: f32, y: f32) {
        let (x, y) = self.called_away(x, y);
        let Some((first, lit)) = self.charged(x, y) else { return };
        self.codex_ran(&lit);
        self.cellar_charged(&lit);
        let (ax, ay) = self.pools.spot(first);
        self.emit(Ev::Arc, ax, ay, lit.len() as f32);
        let draws = self.party_draws();
        let stands = |x: f32, y: f32| lit.contains(&self.pools.cell(x, y));
        let hit: Vec<u32> = self.mobs.iter().filter(|m| m.h < 0.4 && !m.gone && m.fightable() && stands(m.x, m.y)).map(|m| m.id).collect();
        // What nobody aimed gives no warning, and leaves the player out.
        let jumps = |p: &crate::state::Player| { let (r, k) = (crate::tuning::limbs::JUMPS * (1. + crate::tuning::heavens::FURTHER * self.high_charge(p.x, p.y)), CELLS as f32); let n = (r * k) as i32; (-n..=n).any(|b| (-n..=n).any(|a| { let (a, b) = (a as f32 / k, b as f32 / k); a.hypotenuse(b) <= r && stands(p.x + a, p.y + b) })) };
        let me = if self.sim.wild { 0 } else { self.everybody().filter(|(k, p)| stands(p.x, p.y) || draws >> k & 1 == 1 && jumps(p)).fold(0u8, |a, (k, _)| a | 1 << k) };
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| hit.contains(&m.id)) {
            if self.prism_feeds(m, 0.) { continue; }
            let iron = m.armour() > 0.2 || m.kind == MobKind::Warden || m.wired() || !m.disarmed() && m.hand_leads();
            self.wound(m, if iron { ARC_IRON } else { ARC_HURTS }, (m.y - ay).arctangent2(m.x - ax), 0.1, crate::ether::Cut::None);
            self.being_shorts(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        // The aftershock climbs a held weapon on the next step. It belongs to an aimed shot only,
        // just like the immediate shock above. Leave any earlier aimed charge alone.
        if !self.sim.wild { self.sim.live = (self.time + crate::tuning::snaps::LIVE, lit); }
        self.each_of(me, |w| w.sear("your own shot, through the wet", ax, ay));
    }
    /// How long what lies on a tile would burn, in seconds.
    pub(crate) fn fuel_on(&self, tx: i32, ty: i32) -> f32 {
        if self.pools.cells.is_empty() { return 0.; }
        Stuff::ALL.into_iter().filter_map(|s| Some((s, s.row().flow.filter(|f| f.fuel > 0.)?))).map(|(s, f)| { f.fuel * (self.pools.on(tx, ty, |o| o == s) / (f.stands * (CELLS * CELLS) as f32 * 0.5)).smaller(1.) }).fold(0., Alike::larger)
    }
    /// Ankle deep in something that puts fires out.
    pub(crate) fn doused_at(&self, x: f32, y: f32) -> bool { self.bath_at(x, y).is_some() }
    /// What that is. Where there is water in it, it is water, whatever has gone through that.
    pub(crate) fn bath_at(&self, x: f32, y: f32) -> Option<Stuff> {
        if self.soaked_at(x, y) { return Some(Stuff::Water); }
        self.pools.place(self.pools.cell(x, y)).and_then(|i| self.pools.cells[i].bare(&douses)).filter(|b| b.1 > 0.15).map(|b| b.0)
    }
    /// Ankle deep in water. That washes and rusts as well, and cools all at once.
    pub(crate) fn soaked_at(&self, x: f32, y: f32) -> bool { self.wades(x, y) || self.streams.spate.showers(self.floor.idx(x, y)) || self.pools.bare_at(x, y, |s| s == Stuff::Water) > 0.15 }
}

impl Grain {
    /// A grain of something that belongs to no creature, and is worth nothing.
    pub(crate) fn dust(x: f32, y: f32, h: f32, v: (f32, f32, f32), stuff: Stuff, rgb: [u8; 3]) -> Grain { Grain::new(x, y, h, v, rgb, stuff, Mind::Fly) }
}
