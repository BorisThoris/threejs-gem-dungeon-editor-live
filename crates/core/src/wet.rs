//! What runs and where it lies. Pools stand in cells a quarter of a tile across, one stuff to a cell, and only cells with
//! something in them exist. What a stuff does on the floor, and what comes of two meeting, is written in the bank
//! (`gem_matter::bank`); this only brings them together.

use crate::ether::{Grain, Mind};
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::heat::{BAKED_COOLS, BURSTS, BURST_STEAMS, FIRE_FADES};
use crate::tuning::wet::*;
use crate::flow::Why;
use gem_matter::{Meet, Stuff, bank::{AIR, ALIGHT, degrees, sears}, meet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { /// Which cell: `y * width + x`, in cells.
    pub at: u32, pub stuff: Stuff, /// 0..1, never more than the stuff `stands`.
    pub deep: f32, /// Degrees. It is only followed for what freezes or melts.
    pub warm: f32, /// What it lies on, if that runs too, and how deep that is. See `flow`.
    pub under: Option<(Stuff, f32)> }
crate::pack::pack!(Cell { at, stuff, deep, warm, under });

#[derive(Clone, Default)]
pub struct Pools { /// Cells across and down.
    pub w: i32, pub h: i32, pub cells: Vec<Cell>, /// Goes up whenever a cell comes, goes or changes stuff, for whoever draws them.
    pub rev: u32,
    /// One more than the place in `cells`; 0 where it is dry.
    of: Vec<u16>, pub(crate) next: usize, /// Which way it runs, and what of it is on its way.
    pub(crate) run: crate::flow::Run }
// `rev` is for whoever draws them, and begins again; `of` says the same as `cells`, and `lie_again` writes it.
crate::pack::pack!(Pools { w, h, cells, next, run } anew { rev: 0, of: vec![] });
impl Pools {
    pub(crate) fn dry(f: &Floor, rev: u32) -> Pools { let (w, h) = (f.w * CELLS, f.h * CELLS); Pools { w, h, cells: vec![], rev: rev + 1, of: vec![0; (w * h) as usize], next: 0, run: Default::default() } }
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
        if let Some(i) = self.place(at) { let c = &mut self.cells[i]; *c = Cell { at, stuff, deep, warm: if c.stuff == stuff { c.warm } else { warm }, under: c.under }; }
        else if self.cells.len() < POOLS_MAX { self.cells.push(Cell { at, stuff, deep, warm, under: None }); self.of[at as usize] = self.cells.len() as u16; }
        else { return false; }
        self.rev += 1;
        self.wake(at);
        true
    }
    /// So much of it lies in this cell, and so warm. For the lab: nothing runs, and nothing meets.
    pub(crate) fn lay(&mut self, at: u32, stuff: Stuff, deep: f32, warm: f32) {
        let Some(f) = stuff.row().flow else { return };
        let was = self.place(at).map(|i| (self.cells[i].stuff, self.cells[i].deep));
        if deep > 0. && self.put(at, stuff, deep.min(f.stands)) && let Some(i) = self.place(at) {
            self.cells[i].warm = warm;
            self.run.came(stuff, deep.min(f.stands));
            if let Some((s, d)) = was { self.run.went(s, d, Why::Broken); }
        }
    }
    /// The same under what lies there. For the lab.
    pub(crate) fn lay_under(&mut self, at: u32, stuff: Stuff, deep: f32) {
        let Some(f) = stuff.row().flow else { return };
        let Some(c) = self.place(at).map(|i| &mut self.cells[i]).filter(|c| c.under.is_none() && c.stuff != stuff && deep > 0.) else { return };
        c.under = Some((stuff, deep.min(f.stands)));
        self.run.came(stuff, deep.min(f.stands));
    }
    /// What is on top there is gone, and what it lay on is there instead.
    pub(crate) fn take(&mut self, i: usize) -> Cell {
        let c = self.cells[i];
        if let Some((stuff, deep)) = c.under { self.cells[i] = Cell { at: c.at, stuff, deep, warm: stuff.row().warmth.comes, under: None }; self.rev += 1; return c; }
        self.cells.swap_remove(i);
        self.of[c.at as usize] = 0;
        if let Some(m) = self.cells.get(i) { self.of[m.at as usize] = i as u16 + 1; }
        self.rev += 1;
        c
    }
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
        self.cells[i].deep -= much;
        self.run.went(s, much, Why::Broken);
        if self.cells[i].deep < 1e-4 { self.take(i); }
        s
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
            self.run.went(s, deep.min(left), Why::Used);
            if deep > left { self.draw(at, below, left); return n; }
            self.draw(at, below, deep);
            left -= deep;
        }
        n - left
    }
    /// Where every cell is, out of the cells. None when two are in one place, or one is nowhere.
    pub(crate) fn lie_again(&mut self, f: &Floor) -> Option<()> {
        if (self.w, self.h) != (f.w * CELLS, f.h * CELLS) || self.cells.len() > POOLS_MAX { return None; }
        self.of = vec![0; (self.w * self.h) as usize];
        for (i, c) in self.cells.iter().enumerate() { let to = self.of.get_mut(c.at as usize).filter(|n| **n == 0)?; *to = i as u16 + 1; }
        self.run.again(self.of.len(), f)
    }
    /// Whether its own books agree with each other.
    pub(crate) fn audit(&self) -> Result<(), String> {
        for (i, c) in self.cells.iter().enumerate() {
            let most = c.stuff.row().flow.map_or(1., |f| f.stands);
            if self.place(c.at) != Some(i) { return Err(format!("pool {i} is not where it says: {c:?}")); }
            if !(c.deep > 0. && c.deep <= most + 1e-4) { return Err(format!("pool {i} is {c:?}, and {:?} stands {most}", c.stuff)); }
        }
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
    pub(crate) fn pour(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) {
        let left = self.flow_lay(stuff, x, y, much, f32::MAX);
        self.pools.run.came(stuff, much);
        self.pools.run.went(stuff, left, if self.floor.tile(x, y) == Tile::Water { Why::Sunk } else { Why::Lost });
    }
    /// Something hot and something wet were in one place. What is left is a few hard crumbs, and steam.
    pub(crate) fn set_hard(&mut self, at: u32, into: Stuff) {
        let (x, y) = self.pools.spot(at);
        for k in 0..3 { let a = whim(at + k) * std::f32::consts::TAU; self.free(Grain::dust(x, y, 0.05, (a.cos() * 0.6, a.sin() * 0.6, 1.4), into, [64, 58, 60])); }
        self.steam(x, y);
    }
    /// Hisses, but not for every cell of a pool.
    pub(crate) fn steam(&mut self, x: f32, y: f32) { if self.time >= self.sim.hiss_at { self.sim.hiss_at = self.time + 0.12; self.emit(Ev::Quench, x, y, 1.); self.noise(x, y, 6., true); } }

    pub(crate) fn wet_step(&mut self) {
        if self.pools.cells.is_empty() { return; }
        // A sixteenth of them a step: they dry slowly, and that is all most of them do.
        let n = self.pools.cells.len().div_ceil(16);
        for _ in 0..n {
            if self.pools.cells.is_empty() { break; }
            let i = self.pools.next % self.pools.cells.len();
            self.pools.next = i + 1;
            let c = self.pools.cells[i];
            let secs = self.pools.cells.len() as f32 / n as f32 * DT;
            // What is hard only ever grows warm.
            let Some(flow) = c.stuff.row().flow else { self.bakes(i, secs); continue };
            if !self.floor.made.is_empty() || !self.secrets.scenes.is_empty() { let (x, y) = self.pools.spot(c.at); if self.kept(x, y) { continue; } }
            // What lies on something else dries as what is left of it: a film on water lasts.
            let deep = if c.under.is_none() { c.deep - secs * flow.stands / flow.lasts } else { let d = c.deep * (1. - (secs / flow.lasts).min(1.)); if d < 0.005 { 0. } else { d } };
            self.pools.run.went(c.stuff, c.deep - deep.max(0.), Why::Dried);
            if deep <= 0. { self.pools.take(i); continue; }
            self.pools.cells[i].deep = deep;
            // Ice over water may be gone after this, and another cell in its place.
            if c.stuff.row().warmth.bakes.is_some() { self.bakes(i, secs); } else { self.thaw(i, secs); }
            if let Some(i) = self.pools.place(c.at) { self.slakes(i, secs); }
            self.pools.wake(c.at);
            if sears(c.stuff) { let (x, y) = self.pools.spot(c.at); self.ignite_by(x, y, 0., crate::blame::Spark::Slag); }
        }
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
        self.turns(i, to, (w.takes * secs).min(1.));
        // By a fire, and not only because the air is warmer than ice.
        if to > air + 1. && !self.pools.at(x, y).is_some_and(|p| p.0 == c.stuff) { self.came(c.stuff, Stuff::Ember, x, y); }
    }
    /// What a cell of the floor has from the fires beside it and from what glows against it, in degrees.
    fn fired(&self, at: u32) -> f32 {
        let (x, y) = self.pools.spot(at);
        let off = |t: i32, p: f32| (t as f32 - p).max(p - t as f32 - 1.).max(0.);
        let fires = self.fires.iter().filter(|f| f.heat > 0.35).map(|f| degrees(ALIGHT) - off(f.x, x).hypot(off(f.y, y)) * FIRE_FADES);
        let glows = (0..4).filter_map(|d| self.pools.place(self.pools.beside(at, d)?)).map(|i| self.pools.cells[i].stuff).filter(|s| sears(*s)).map(|s| s.row().warmth.comes);
        fires.chain(glows).fold(self.sky_air(x, y), f32::max)
    }
    /// What bakes grows hot beside a fire, as slowly as its row says, and in the end it is that instead. While water is in it, it
    /// grows no hotter than water does, and there it bursts.
    fn bakes(&mut self, i: usize, secs: f32) {
        let c = self.pools.cells[i];
        let Some((at, long, into)) = c.stuff.row().warmth.bakes else { return };
        let (to, by) = (self.fired(c.at), (at - AIR) / long * secs);
        if to <= AIR + 1. && c.warm <= AIR + 1. { return; }
        let boils = Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX);
        if to > boils && c.warm >= boils - by && c.warm < at && self.heap_soaked(c.at) {
            // What is loose is blown about by it, and what is hard only waits until it is dry.
            if gem_matter::bank::rests(c.stuff).is_some() { self.bursts(c.at); }
            return;
        }
        let warm = c.warm + (to - c.warm).clamp(-by * BAKED_COOLS, by);
        self.pools.cells[i].warm = warm;
        if warm < at { return; }
        self.pools.cells[i].stuff = into;
        self.pools.rev += 1;
        self.pools.run.went(c.stuff, c.deep, Why::Turned);
        self.pools.run.came(into, c.deep);
        let (x, y) = self.pools.spot(c.at);
        self.codex_saw(c.stuff, crate::codex::Trait::Bakes, x, y);
    }
    /// Steam goes out of a cell and takes some of it along: that flies as grains, and lies again as what it was.
    fn bursts(&mut self, at: u32) {
        let (x, y) = self.pools.spot(at);
        let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return };
        let n = ((c.deep / DROP) as u32).min(BURSTS);
        if let Some(i) = self.pools.place(at) { self.pools.cells[i].warm = AIR; }
        let rgb = c.stuff.rgb().unwrap_or([200; 3]);
        self.pools.lift(at, n as f32 * DROP);
        for k in 0..n {
            let (a, v) = (whim(at + k) * std::f32::consts::TAU, whim(at ^ (k + 1) << 8));
            self.free(Grain::dust(x, y, c.deep * crate::tuning::heaps::HIGH + 0.05, (a.cos() * (0.5 + v), a.sin() * (0.5 + v), 1.4 + 1.4 * v), c.stuff, rgb));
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
        if self.pools.w == 0 { return None; }
        let (w, h) = (self.pools.w, self.pools.h);
        let wet = |c: u32| match self.pools.place(c) { Some(i) => self.pools.cells[i].carries(), None => { let p = self.pools.spot(c); self.watery(p.0, p.1) } };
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
        let Some((first, lit)) = self.charged(x, y) else { return };
        self.codex_ran(&lit);
        let (ax, ay) = self.pools.spot(first);
        self.emit(Ev::Arc, ax, ay, lit.len() as f32);
        let stands = |x: f32, y: f32| lit.contains(&self.pools.cell(x, y));
        let hit: Vec<u32> = self.mobs.iter().filter(|m| m.h < 0.4 && !m.gone && m.fightable() && stands(m.x, m.y)).map(|m| m.id).collect();
        // What nobody aimed gives no warning, and leaves the player out.
        let jumps = || { let (r, k) = (crate::tuning::limbs::JUMPS, CELLS as f32); let n = (r * k) as i32; (-n..=n).any(|b| (-n..=n).any(|a| { let (a, b) = (a as f32 / k, b as f32 / k); a.hypot(b) <= r && stands(self.player.x + a, self.player.y + b) })) };
        let me = !self.sim.wild && (stands(self.player.x, self.player.y) || self.draws_charge() && jumps());
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| hit.contains(&m.id)) {
            if self.prism_feeds(m, 0.) { continue; }
            let iron = m.armour() > 0.2 || m.kind == MobKind::Warden || m.wired() || !m.disarmed() && m.hand_leads();
            self.wound(m, if iron { ARC_IRON } else { ARC_HURTS }, (m.y - ay).atan2(m.x - ax), 0.1, crate::ether::Cut::None);
            self.being_shorts(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.sim.live = (self.time + crate::tuning::snaps::LIVE, lit.clone());
        if me { self.sear("your own shot, through the wet", ax, ay); }
    }
    /// How long what lies on a tile would burn, in seconds.
    pub(crate) fn fuel_on(&self, tx: i32, ty: i32) -> f32 {
        if self.pools.cells.is_empty() { return 0.; }
        Stuff::ALL.into_iter().filter_map(|s| Some((s, s.row().flow.filter(|f| f.fuel > 0.)?))).map(|(s, f)| { f.fuel * (self.pools.on(tx, ty, |o| o == s) / (f.stands * (CELLS * CELLS) as f32 * 0.5)).min(1.) }).fold(0., f32::max)
    }
    /// Ankle deep in something that puts fires out.
    pub(crate) fn doused_at(&self, x: f32, y: f32) -> bool { self.wades(x, y) || self.pools.place(self.pools.cell(x, y)).and_then(|i| self.pools.cells[i].bare(&douses)).is_some_and(|b| b.1 > 0.15) }
}
/// Whether fire goes out under it.
pub fn smothers(s: Stuff) -> bool { matches!(meet(s, Stuff::Ember), Some((Meet::Smother, true))) }
/// Whether fire goes out in it.
pub fn douses(s: Stuff) -> bool { matches!(meet(s, Stuff::Ember), Some((Meet::Quench, _))) }

impl Grain {
    /// A grain of something that belongs to no creature, and is worth nothing.
    pub(crate) fn dust(x: f32, y: f32, h: f32, v: (f32, f32, f32), stuff: Stuff, rgb: [u8; 3]) -> Grain { Grain::new(x, y, h, v, rgb, stuff, Mind::Fly) }
}
