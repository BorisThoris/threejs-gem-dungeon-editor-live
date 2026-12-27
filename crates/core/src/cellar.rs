//! An ether plate or a hand generator feeds iron let into the paving. Its middle is missing.
//! The floor and charge flood read the same cells. A conducting spill can bridge the gap.
use crate::made::Made;
use crate::map::{Floor, ThingKind};
use crate::paving::{GAP, Grain, TILE};
use crate::state::World;
use crate::tuning::{made::STRIP, wet::CELLS};
use gem_matter::Stuff;
use std::collections::BTreeSet;

// An electric latch stays up. The same iron bars and clearance rules as a counterweight cage.
const LIFTING: u8 = 4;
const OPEN: u8 = 5;

/// Lever variation reserved for the hand generator. It has no mechanical chain.
pub(crate) const ENGINE: u8 = 4;
const HALF: i32 = STRIP / 2;

#[derive(Clone, Copy)]
pub(crate) struct Strip { joint: (i32, i32), ends: [(i32, i32); 2], missing: [u32; 2], source: usize, bars: usize }
impl Floor {
    // At most one of each kind per floor. The two chambers can coexist and have independent latches.
    pub(crate) fn strip(&self, r: usize) -> Option<Strip> {
        let engine = match self.made_of(r)? { Made::Cellar => false, Made::Machine => true, _ => return None };
        let a = self.things.iter().find(|t| t.room == r && if engine { t.kind == ThingKind::Lever && t.v == ENGINE } else { t.kind == ThingKind::Plate })?;
        let b = self.things.iter().find(|t| t.room == r && t.kind == ThingKind::Cage)?;
        let (x, y) = (a.x as i32, a.y as i32);
        let (u, v) = (b.x as i32, b.y as i32);
        let joint = if engine {
            if a.out().0.abs() > 0.5 { (x, v) } else { (u, y) }
        } else { ((x + u) / 2, (y + v) / 2) };
        let mut ends = [(x - joint.0, y - joint.1), (u - joint.0, v - joint.1)];
        for d in &mut ends {
            if !matches!((d.0.abs(), d.1.abs()), (HALF, 0) | (0, HALF)) { return None; }
            *d = (d.0.signum(), d.1.signum());
        }
        let mut missing = [0; 2];
        for t in self.things.iter().filter(|t| !t.gone && crate::ground::open(t)) {
            let (x, y) = (t.x as i32 - joint.0, t.y as i32 - joint.1);
            for (i, d) in ends.iter().enumerate() {
                let k = x * d.0 + y * d.1;
                if (0..=HALF).contains(&k) && (x, y) == (k * d.0, k * d.1) { missing[i] |= 1 << k; }
            }
        }
        Some(Strip { joint: (joint.0 * CELLS + CELLS / 2, joint.1 * CELLS + CELLS / 2), ends, missing, source: a.id, bars: b.id })
    }
}
impl Strip {
    /// Direction and distance from the missing joint. A hole in the floor takes its iron too.
    fn offset(self, c: u32, w: i32) -> Option<((i32, i32), i32)> {
        let (x, y) = (c as i32 % w - self.joint.0, c as i32 / w - self.joint.1);
        for (i, d) in self.ends.into_iter().enumerate() {
            let k = x * d.0 + y * d.1;
            if !(0..=HALF * CELLS).contains(&k) || (x, y) != (k * d.0, k * d.1) { continue; }
            let tile = if d.0 + d.1 > 0 { (k + CELLS / 2) / CELLS } else { (k + (CELLS - 1) / 2) / CELLS };
            if self.missing[i] & (1 << tile) == 0 { return Some((d, k)); }
        }
        None
    }
    pub(crate) fn iron(self, c: u32, w: i32) -> bool { self.offset(c, w).is_some_and(|(_, k)| k > 0) }
    pub(crate) fn inlay(self, out: &mut [Grain], x: i32, y: i32, width: i32) {
        const SIDE: i32 = TILE / CELLS;
        for j in 0..CELLS { for i in 0..CELLS {
            let c = ((y * CELLS + j) * width * CELLS + x * CELLS + i) as u32;
            let Some((d, k)) = self.offset(c, width * CELLS) else { continue };
            let iron = k > 0;
            for v in 0..SIDE { for u in 0..SIDE {
                let across = if d.0 == 0 { u } else { v };
                if (across - SIDE / 2).abs() > 1 { continue; }
                let k = ((j * SIDE + v) * TILE + i * SIDE + u) as usize;
                out[k] = if iron { Grain { high: -1, tone: 1, of: Some((1 << 31 | c, Stuff::Iron)) } } else { GAP };
            } }
        } }
    }
}

impl World {
    pub(crate) fn strip_pulse(&mut self, x: f32, y: f32) {
        let was = std::mem::replace(&mut self.sim.wild, true);
        self.arc(x, y);
        self.sim.wild = was;
    }
    pub(crate) fn cellar_charged(&mut self, lit: &BTreeSet<u32>) {
        for m in &self.floor.made {
            let Some(s) = self.floor.strip(m.room) else { continue };
            let b = &self.floor.things[s.bars];
            if b.gone || b.state != 0 || !lit.contains(&self.pools.cell(b.x, b.y)) { continue; }
            self.floor.things[s.bars].state = LIFTING;
            self.floor.things[s.source].on = true;
        }
    }
    pub(crate) fn cellar_prize(&mut self, i: usize) {
        let b = &mut self.floor.things[i];
        if b.state == OPEN { return; }
        b.state = OPEN;
        let (x, y, room) = (b.x, b.y, b.room);
        self.floor.add_thing(ThingKind::Gem, x, y, room);
    }
}
