//! What runs and where it lies. Pools stand in cells a quarter of a tile across, one stuff to a cell, and only cells with
//! something in them exist. What a stuff does on the floor, and what comes of two meeting, is written in the bank
//! (`gem_matter::bank`); this only brings them together.

use crate::ether::{Grain, Mind};
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::wet::*;
use gem_matter::{Meet, Stuff, bank::{AIR, carries, sears}, meet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { /// Which cell: `y * width + x`, in cells.
    pub at: u32, pub stuff: Stuff, /// 0..1, never more than the stuff `stands`.
    pub deep: f32, /// Degrees. It is only followed for what freezes or melts.
    pub warm: f32 }
crate::pack::pack!(Cell { at, stuff, deep, warm });

#[derive(Clone, Default)]
pub struct Pools { /// Cells across and down.
    pub w: i32, pub h: i32, pub cells: Vec<Cell>, /// Goes up whenever a cell comes, goes or changes stuff, for whoever draws them.
    pub rev: u32,
    /// One more than the place in `cells`; 0 where it is dry.
    of: Vec<u16>, pub(crate) next: usize }
// `rev` is for whoever draws them, and begins again; `of` says the same as `cells`, and `lie_again` writes it.
crate::pack::pack!(Pools { w, h, cells, next } anew { rev: 0, of: vec![] });
impl Pools {
    pub(crate) fn dry(f: &Floor, rev: u32) -> Pools { let (w, h) = (f.w * CELLS, f.h * CELLS); Pools { w, h, cells: vec![], rev: rev + 1, of: vec![0; (w * h) as usize], next: 0 } }
    pub(crate) fn cell(&self, x: f32, y: f32) -> u32 { let c = |v: f32, n: i32| ((v * CELLS as f32) as i32).clamp(0, n - 1); (c(y, self.h) * self.w + c(x, self.w)) as u32 }
    /// The middle of a cell, in the world.
    pub fn spot(&self, at: u32) -> (f32, f32) { let k = 1. / CELLS as f32; (((at as i32 % self.w) as f32 + 0.5) * k, ((at as i32 / self.w) as f32 + 0.5) * k) }
    pub(crate) fn place(&self, at: u32) -> Option<usize> { (*self.of.get(at as usize)? as usize).checked_sub(1) }
    /// What lies at a point, and how deep.
    pub fn at(&self, x: f32, y: f32) -> Option<(Stuff, f32)> { if self.cells.is_empty() { return None; } self.place(self.cell(x, y)).map(|i| (self.cells[i].stuff, self.cells[i].deep)) }
    /// How much of what `is` says lies on a tile: 1 is one cell, full.
    pub fn on(&self, tx: i32, ty: i32, is: impl Fn(Stuff) -> bool) -> f32 { self.tile(tx, ty).filter_map(|c| self.place(c)).map(|i| self.cells[i]).filter(|c| is(c.stuff)).map(|c| c.deep).sum() }
    fn tile(&self, tx: i32, ty: i32) -> impl Iterator<Item = u32> + use<> { let (w, h) = (self.w, self.h); (0..CELLS * CELLS).map(move |k| (tx * CELLS + k % CELLS, ty * CELLS + k / CELLS)).filter(move |c| c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h).map(move |c| (c.1 * w + c.0) as u32) }
    pub(crate) fn put(&mut self, at: u32, stuff: Stuff, deep: f32) -> bool {
        let warm = stuff.row().warmth.comes;
        if let Some(i) = self.place(at) { let c = &mut self.cells[i]; *c = Cell { at, stuff, deep, warm: if c.stuff == stuff { c.warm } else { warm } }; }
        else if self.cells.len() < POOLS_MAX { self.cells.push(Cell { at, stuff, deep, warm }); self.of[at as usize] = self.cells.len() as u16; }
        else { return false; }
        self.rev += 1;
        true
    }
    /// So much of it lies in this cell, and so warm. For the lab: nothing runs, and nothing meets.
    pub(crate) fn lay(&mut self, at: u32, stuff: Stuff, deep: f32, warm: f32) {
        let Some(f) = stuff.row().flow else { return };
        if deep > 0. && self.put(at, stuff, deep.min(f.stands)) && let Some(i) = self.place(at) { self.cells[i].warm = warm; }
    }
    fn take(&mut self, i: usize) -> Cell {
        let c = self.cells.swap_remove(i);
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
        if let Some((_, into)) = turns { c.stuff = into; self.rev += 1; }
        turns.map(|t| t.1)
    }
    /// So many degrees more. It turns when it is next looked at.
    pub(crate) fn warm(&mut self, x: f32, y: f32, by: f32) { if let Some(i) = self.place(self.cell(x, y)) { self.cells[i].warm += by; } }
    /// Ice over water that has no bottom: it came out of that, and goes back into it.
    pub(crate) fn skin_over(&mut self, x: f32, y: f32, ice: Stuff) -> bool { let at = self.cell(x, y); self.put(at, ice, ice.row().flow.map_or(0.1, |f| f.stands)) }
    /// So much less in a cell. Says what of.
    pub(crate) fn lift(&mut self, at: u32, much: f32) -> Stuff {
        let i = self.place(at).expect("somebody has just seen it");
        let s = self.cells[i].stuff;
        self.cells[i].deep -= much;
        if self.cells[i].deep < 1e-4 { self.take(i); }
        s
    }
    /// Takes up to `n` of what `is` says off a tile; says how much there was to take.
    pub(crate) fn drain(&mut self, tx: i32, ty: i32, n: f32, is: impl Fn(Stuff) -> bool) -> f32 {
        let mut left = n;
        for at in self.tile(tx, ty) {
            let Some(i) = self.place(at).filter(|i| is(self.cells[*i].stuff)) else { continue };
            if self.cells[i].deep > left { self.cells[i].deep -= left; return n; }
            left -= self.take(i).deep;
        }
        n - left
    }
    /// Where every cell is, out of the cells. None when two are in one place, or one is nowhere.
    pub(crate) fn lie_again(&mut self, f: &Floor) -> Option<()> {
        if (self.w, self.h) != (f.w * CELLS, f.h * CELLS) || self.cells.len() > POOLS_MAX { return None; }
        self.of = vec![0; (self.w * self.h) as usize];
        for (i, c) in self.cells.iter().enumerate() { let to = self.of.get_mut(c.at as usize).filter(|n| **n == 0)?; *to = i as u16 + 1; }
        Some(())
    }
    /// Whether its own books agree with each other.
    pub(crate) fn audit(&self) -> Result<(), String> {
        for (i, c) in self.cells.iter().enumerate() {
            let most = c.stuff.row().flow.map_or(c.stuff.row().grows.is_some() as u8 as f32, |f| f.stands);
            if self.place(c.at) != Some(i) { return Err(format!("pool {i} is not where it says: {c:?}")); }
            if !(c.deep > 0. && c.deep <= most + 1e-4) { return Err(format!("pool {i} is {c:?}, and {:?} stands {most}", c.stuff)); }
        }
        let n = self.of.iter().filter(|n| **n > 0).count();
        if n != self.cells.len() { return Err(format!("{} pools, {n} of them on the map", self.cells.len())); }
        Ok(())
    }
}

/// One is the other, frozen.
fn kin(a: Stuff, b: Stuff) -> bool { [(a, b), (b, a)].iter().any(|(a, b)| a.row().warmth.melts.is_some_and(|m| m.1 == *b)) }

/// The same for a cell every time: edges of pools are ragged, and always the same way.
fn whim(at: u32) -> f32 { (at.wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }

impl World {
    /// Lets `much` (1: one cell, full) of a stuff go at a point. It fills what is nearest and goes on from there.
    pub(crate) fn pour(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) {
        let Some(flow) = stuff.row().flow else { return };
        let (w, h) = (self.pools.w, self.pools.h);
        if w == 0 || !self.floor.tile(x, y).open() || self.floor.tile(x, y) == Tile::Water { return; }
        let from = self.pools.cell(x, y);
        let far = |c: u32| { let (dx, dy) = ((c as i32 % w - from as i32 % w) as f32, (c as i32 / w - from as i32 / w) as f32); dx.hypot(dy) + 1.6 * whim(c) };
        // A wall nobody has broken and a vault nobody has opened are walls.
        let shut: Vec<(i32, i32)> = self.floor.doors.iter().filter(|d| d.kind != DoorKind::Door && d.open == 0.).flat_map(|d| d.tiles()).collect();
        if shut.contains(&(x.floor() as i32, y.floor() as i32)) { return; }
        let (mut left, mut edge, mut been) = (much, vec![(0f32, from)], vec![from]);
        // Nearest first, so it spreads round; walls turn it, doors do not.
        while left > 0. && been.len() < REACHES {
            let Some(k) = (0..edge.len()).min_by(|a, b| edge[*a].0.total_cmp(&edge[*b].0)) else { break };
            let (_, at) = edge.swap_remove(k);
            let was = self.pools.place(at).map(|i| self.pools.cells[i]);
            match was {
                Some(c) if c.stuff == stuff => { let take = (flow.stands - c.deep).min(left); if take > 0. { left -= take; self.pools.put(at, stuff, c.deep + take); } }
                Some(c) => match meet(stuff, c.stuff) {
                    Some((Meet::Set(into), _)) => { left -= c.deep; let i = self.pools.place(at).expect("just seen"); self.pools.take(i); self.set_hard(at, into); let (x, y) = self.pools.spot(at); self.came(stuff, c.stuff, x, y); }
                    // They do not mix: it goes round, or over what is hardly there.
                    _ => { if c.deep < 0.1 && !kin(stuff, c.stuff) { let take = flow.stands.min(left); left -= take; self.pools.put(at, stuff, take); } }
                },
                None => { let take = flow.stands.min(left); if !self.pools.put(at, stuff, take) { return; } left -= take; }
            }
            let (cx, cy) = (at as i32 % w, at as i32 / w);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h { continue; }
                let (n, tile) = ((ny * w + nx) as u32, self.floor.tiles[(ny / CELLS * self.floor.w + nx / CELLS) as usize]);
                if tile.open() && tile != Tile::Water && !been.contains(&n) && !shut.contains(&(nx / CELLS, ny / CELLS)) { been.push(n); edge.push((far(n), n)); }
            }
        }
    }
    /// Something hot and something wet were in one place. What is left is a few hard crumbs, and steam.
    fn set_hard(&mut self, at: u32, into: Stuff) {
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
            let Some(flow) = c.stuff.row().flow else { continue };
            if !self.floor.made.is_empty() { let (x, y) = self.pools.spot(c.at); if self.kept(x, y) { continue; } }
            let secs = self.pools.cells.len() as f32 / n as f32 * DT;
            let deep = c.deep - secs * flow.stands / flow.lasts;
            if deep <= 0. { self.pools.take(i); continue; }
            self.pools.cells[i].deep = deep;
            self.thaw(i, secs);
            if sears(c.stuff) { let (x, y) = self.pools.spot(c.at); self.ignite_by(x, y, 0., crate::blame::Spark::Slag); }
        }
        // Water puts out what burns beside it.
        for i in 0..self.fires.len() {
            let f = self.fires[i];
            if f.fuel <= 0. || self.pools.on(f.x, f.y, douses) < QUENCHES { continue; }
            self.came_to_fire(Meet::Quench, f.x, f.y);
            self.pools.drain(f.x, f.y, QUENCHES, douses);
            (self.fires[i].fuel, self.fires[i].heat) = (0., 0.);
            self.sim.doused.push((f.x, f.y));
            self.steam(f.x as f32 + 0.5, f.y as f32 + 0.5);
        }
    }
    /// What freezes or melts goes the way of the air about it, or of a fire.
    fn thaw(&mut self, i: usize, secs: f32) {
        let c = self.pools.cells[i];
        let w = c.stuff.row().warmth;
        if w.melts.is_none() && (w.freezes.is_none() || c.warm >= AIR - 0.5) { return; }
        let (x, y) = self.pools.spot(c.at);
        let to = if w.melts.is_some() { self.about(x, y) } else { AIR };
        self.turns(i, to, (w.takes * secs).min(1.));
        // By a fire, and not only because the air is warmer than ice.
        if to > AIR + 1. && !self.pools.at(x, y).is_some_and(|p| p.0 == c.stuff) { self.came(c.stuff, Stuff::Ember, x, y); }
    }
    /// The one way anything on the floor grows warmer or colder. Says whether it has frozen.
    fn turns(&mut self, i: usize, to: f32, k: f32) -> bool {
        let Some(into) = self.pools.drift(i, to, k) else { return false };
        let ice = into.row().warmth.melts.is_some();
        // A skin over standing water is that water again.
        let (x, y) = self.pools.spot(self.pools.cells[i].at);
        if !ice && self.floor.tile(x, y) == Tile::Water { self.pools.take(i); }
        ice
    }
    pub(crate) fn chill(&mut self, x: f32, y: f32, to: f32, k: f32) -> bool { self.pools.place(self.pools.cell(x, y)).is_some_and(|i| self.turns(i, to, k)) }
    /// A charge comes down here. It runs through every pool that touches this one and will carry it, and through whoever is in
    /// them, whoever that is.
    pub(crate) fn arc(&mut self, x: f32, y: f32) {
        if self.pools.w == 0 { return; }
        let (w, h) = (self.pools.w, self.pools.h);
        let wet = |c: u32| match self.pools.place(c) { Some(i) => carries(self.pools.cells[i].stuff), None => { let p = self.pools.spot(c); self.floor.tile(p.0, p.1) == Tile::Water } };
        let from = self.pools.cell(x, y);
        // It does not have to come down on the very cell.
        let near = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).map(|(a, b)| ((from as i32 % w + a).clamp(0, w - 1) + (from as i32 / w + b).clamp(0, h - 1) * w) as u32).find(|c| wet(*c));
        let Some(first) = near else { return };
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
        let (ax, ay) = self.pools.spot(first);
        self.emit(Ev::Arc, ax, ay, lit.len() as f32);
        let stands = |x: f32, y: f32| lit.contains(&self.pools.cell(x, y));
        let hit: Vec<u32> = self.mobs.iter().filter(|m| m.h < 0.4 && !m.gone && m.fightable() && stands(m.x, m.y)).map(|m| m.id).collect();
        let me = stands(self.player.x, self.player.y);
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| hit.contains(&m.id)) {
            let iron = m.armour() > 0.2 || m.kind == MobKind::Warden;
            self.wound(m, if iron { ARC_IRON } else { ARC_HURTS }, (m.y - ay).atan2(m.x - ax), 0.1, crate::ether::Cut::None);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if me { self.sear("your own shot, through the wet", ax, ay); }
    }
    /// How long what lies on a tile would burn, in seconds.
    pub(crate) fn fuel_on(&self, tx: i32, ty: i32) -> f32 {
        if self.pools.cells.is_empty() { return 0.; }
        [Stuff::Oil, Stuff::Tallow].into_iter().map(|s| { let f = s.row().flow.expect("it runs"); f.fuel * (self.pools.on(tx, ty, |o| o == s) / (f.stands * (CELLS * CELLS) as f32 * 0.5)).min(1.) }).fold(0., f32::max)
    }
    /// Ankle deep in something that puts fires out.
    pub(crate) fn doused_at(&self, x: f32, y: f32) -> bool { self.wades(x, y) || self.pools.at(x, y).is_some_and(|(s, d)| douses(s) && d > 0.15) }
}
/// Whether fire goes out in it.
pub fn douses(s: Stuff) -> bool { matches!(meet(s, Stuff::Ember), Some((Meet::Quench, _))) }

impl Grain {
    /// A grain of something that belongs to no creature, and is worth nothing.
    pub(crate) fn dust(x: f32, y: f32, h: f32, v: (f32, f32, f32), stuff: Stuff, rgb: [u8; 3]) -> Grain { Grain::new(x, y, h, v, rgb, stuff, Mind::Fly) }
}
