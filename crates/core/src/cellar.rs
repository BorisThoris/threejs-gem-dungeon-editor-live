//! An ether plate feeds a length of iron let into the paving. Its middle is missing.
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

#[derive(Clone, Copy)]
pub(crate) struct Strip { start: (i32, i32), along: (i32, i32), missing: u32, plate: usize, bars: usize }
impl Floor {
    // At most one of each kind of made room on a floor. Both ends are fixed furniture, even when broken.
    pub(crate) fn cellar_strip(&self) -> Option<Strip> {
        let r = self.made.iter().find(|m| m.what == Made::Cellar)?.room;
        let a = self.things.iter().find(|t| t.room == r && t.kind == ThingKind::Plate)?;
        let b = self.things.iter().find(|t| t.room == r && t.kind == ThingKind::Cage)?;
        let (x, y) = (a.x as i32, a.y as i32);
        let (dx, dy) = (b.x as i32 - x, b.y as i32 - y);
        if !matches!((dx.abs(), dy.abs()), (STRIP, 0) | (0, STRIP)) { return None; }
        let along = (dx.signum(), dy.signum());
        let mut missing = 0;
        for t in self.things.iter().filter(|t| !t.gone && crate::ground::open(t)) {
            let (u, v) = (t.x as i32 - x, t.y as i32 - y);
            let k = u * along.0 + v * along.1;
            if (0..=STRIP).contains(&k) && (u, v) == (k * along.0, k * along.1) { missing |= 1 << k; }
        }
        Some(Strip { start: (x * CELLS + CELLS / 2, y * CELLS + CELLS / 2), along, missing, plate: a.id, bars: b.id })
    }
}
impl Strip {
    fn offset(self, c: u32, w: i32) -> Option<i32> {
        let (x, y) = (c as i32 % w - self.start.0, c as i32 / w - self.start.1);
        let d = x * self.along.0 + y * self.along.1;
        if !(0..=STRIP * CELLS).contains(&d) || (x, y) != (d * self.along.0, d * self.along.1) { return None; }
        let tile = if self.along.0 + self.along.1 > 0 { (d + CELLS / 2) / CELLS } else { (d + (CELLS - 1) / 2) / CELLS };
        (self.missing & (1 << tile) == 0).then_some(d)
    }
    pub(crate) fn iron(self, c: u32, w: i32) -> bool {
        self.offset(c, w).is_some_and(|d| d != STRIP * CELLS / 2)
    }
    pub(crate) fn inlay(self, out: &mut [Grain], x: i32, y: i32, width: i32) {
        const SIDE: i32 = TILE / CELLS;
        for j in 0..CELLS { for i in 0..CELLS {
            let c = ((y * CELLS + j) * width * CELLS + x * CELLS + i) as u32;
            if self.offset(c, width * CELLS).is_none() { continue; }
            let iron = self.iron(c, width * CELLS);
            for v in 0..SIDE { for u in 0..SIDE {
                let across = if self.along.0 == 0 { u } else { v };
                if (across - SIDE / 2).abs() > 1 { continue; }
                let k = ((j * SIDE + v) * TILE + i * SIDE + u) as usize;
                out[k] = if iron { Grain { high: -1, tone: 1, of: Some((1 << 31 | c, Stuff::Iron)) } } else { GAP };
            } }
        } }
    }
}

impl World {
    pub(crate) fn cellar_charged(&mut self, lit: &BTreeSet<u32>) {
        let Some(s) = self.floor.cellar_strip() else { return };
        let b = &self.floor.things[s.bars];
        if b.gone || b.state != 0 || !lit.contains(&self.pools.cell(b.x, b.y)) { return; }
        self.floor.things[s.bars].state = LIFTING;
        self.floor.things[s.plate].on = true;
    }
    pub(crate) fn cellar_prize(&mut self, i: usize) {
        let b = &mut self.floor.things[i];
        if b.state == OPEN { return; }
        b.state = OPEN;
        let (x, y, room) = (b.x, b.y, b.room);
        self.floor.add_thing(ThingKind::Gem, x, y, room);
    }
}
