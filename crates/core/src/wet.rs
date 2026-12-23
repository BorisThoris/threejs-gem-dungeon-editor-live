//! What runs and where it lies. Pools stand in cells a quarter of a tile across, one stuff to a cell, and only cells with
//! something in them exist. What a stuff does on the floor, and what comes of two meeting, is written in the bank
//! (`gem_matter::bank`); this only brings them together.

use crate::ether::{Grain, Mind};
use crate::map::*;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::wet::*;
use gem_matter::{Meet, Stuff, bank::{carries, sears}, meet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell { /// Which cell: `y * width + x`, in cells.
    pub at: u32, pub stuff: Stuff, /// 0..1, never more than the stuff `stands`.
    pub deep: f32 }

#[derive(Clone, Default)]
pub struct Pools { /// Cells across and down.
    pub w: i32, pub h: i32, pub cells: Vec<Cell>, /// Goes up whenever a cell comes, goes or changes stuff, for whoever draws them.
    pub rev: u32,
    /// One more than the place in `cells`; 0 where it is dry.
    of: Vec<u16>, next: usize }
impl Pools {
    pub(crate) fn dry(f: &Floor, rev: u32) -> Pools { let (w, h) = (f.w * CELLS, f.h * CELLS); Pools { w, h, cells: vec![], rev: rev + 1, of: vec![0; (w * h) as usize], next: 0 } }
    fn cell(&self, x: f32, y: f32) -> u32 { let c = |v: f32, n: i32| ((v * CELLS as f32) as i32).clamp(0, n - 1); (c(y, self.h) * self.w + c(x, self.w)) as u32 }
    /// The middle of a cell, in the world.
    pub fn spot(&self, at: u32) -> (f32, f32) { let k = 1. / CELLS as f32; (((at as i32 % self.w) as f32 + 0.5) * k, ((at as i32 / self.w) as f32 + 0.5) * k) }
    fn place(&self, at: u32) -> Option<usize> { (*self.of.get(at as usize)? as usize).checked_sub(1) }
    /// What lies at a point, and how deep.
    pub fn at(&self, x: f32, y: f32) -> Option<(Stuff, f32)> { if self.cells.is_empty() { return None; } self.place(self.cell(x, y)).map(|i| (self.cells[i].stuff, self.cells[i].deep)) }
    /// How much of what `is` says lies on a tile: 1 is one cell, full.
    pub fn on(&self, tx: i32, ty: i32, is: impl Fn(Stuff) -> bool) -> f32 { self.tile(tx, ty).filter_map(|c| self.place(c)).map(|i| self.cells[i]).filter(|c| is(c.stuff)).map(|c| c.deep).sum() }
    fn tile(&self, tx: i32, ty: i32) -> impl Iterator<Item = u32> + use<> { let (w, h) = (self.w, self.h); (0..CELLS * CELLS).map(move |k| (tx * CELLS + k % CELLS, ty * CELLS + k / CELLS)).filter(move |c| c.0 >= 0 && c.1 >= 0 && c.0 < w && c.1 < h).map(move |c| (c.1 * w + c.0) as u32) }
    fn put(&mut self, at: u32, stuff: Stuff, deep: f32) -> bool {
        if let Some(i) = self.place(at) { self.cells[i] = Cell { at, stuff, deep }; }
        else if self.cells.len() < POOLS_MAX { self.cells.push(Cell { at, stuff, deep }); self.of[at as usize] = self.cells.len() as u16; }
        else { return false; }
        self.rev += 1;
        true
    }
    fn take(&mut self, i: usize) -> Cell {
        let c = self.cells.swap_remove(i);
        self.of[c.at as usize] = 0;
        if let Some(m) = self.cells.get(i) { self.of[m.at as usize] = i as u16 + 1; }
        self.rev += 1;
        c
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
    /// Whether its own books agree with each other.
    pub(crate) fn audit(&self) -> Result<(), String> {
        for (i, c) in self.cells.iter().enumerate() {
            let most = c.stuff.row().flow.map_or(0., |f| f.stands);
            if self.place(c.at) != Some(i) { return Err(format!("pool {i} is not where it says: {c:?}")); }
            if !(c.deep > 0. && c.deep <= most + 1e-4) { return Err(format!("pool {i} is {c:?}, and {:?} stands {most}", c.stuff)); }
        }
        let n = self.of.iter().filter(|n| **n > 0).count();
        if n != self.cells.len() { return Err(format!("{} pools, {n} of them on the map", self.cells.len())); }
        Ok(())
    }
}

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
                    _ => { if c.deep < 0.1 { let take = flow.stands.min(left); left -= take; self.pools.put(at, stuff, take); } }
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
            let deep = c.deep - self.pools.cells.len() as f32 / n as f32 * DT * flow.stands / flow.lasts;
            if deep <= 0. { self.pools.take(i); continue; }
            self.pools.cells[i].deep = deep;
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
    /// A charge comes down here. It runs through every pool that touches this one and will carry it, and through whoever is in
    /// them, whoever that is.
    pub(crate) fn arc(&mut self, x: f32, y: f32) {
        if self.pools.w == 0 { return; }
        let (w, h) = (self.pools.w, self.pools.h);
        let wet = |c: u32| self.pools.place(c).is_some_and(|i| carries(self.pools.cells[i].stuff)) || { let p = self.pools.spot(c); self.floor.tile(p.0, p.1) == Tile::Water };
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
    pub(crate) fn doused_at(&self, x: f32, y: f32) -> bool { self.floor.tile(x, y) == Tile::Water || self.pools.at(x, y).is_some_and(|(s, d)| douses(s) && d > 0.15) }
}
/// Whether fire goes out in it.
pub fn douses(s: Stuff) -> bool { matches!(meet(s, Stuff::Ember), Some((Meet::Quench, _))) }

impl Grain {
    /// A grain of something that belongs to no creature, and is worth nothing.
    pub(crate) fn dust(x: f32, y: f32, h: f32, v: (f32, f32, f32), stuff: Stuff, rgb: [u8; 3]) -> Grain { Grain::new(x, y, h, v, rgb, stuff, Mind::Fly) }
}
