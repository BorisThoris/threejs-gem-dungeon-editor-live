//! Rock that falling water strikes is wet there, and stays so for a while: it runs down over the stone and dries. Kept only for the
//! rock that has been struck, in cells as wide as half a tile, from the foot of the fall it stands beside to its lip. A little of what
//! goes over clings to the rock and runs down it too, as long as anything goes over.

use gem_matter::same::Alike;
use gem_matter::V;
use crate::map::Floor;
use crate::state::*;
use crate::tuning::{DT, drench::*};

/// One tile of rock: where, how high its lowest cells begin and how far up the last of them reach, and how wet each cell is, 0 to 1, row by row from below.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Side { pub tile: u32, pub foot: f32, pub tall: f32, pub wet: [f32; COLS * ROWS] }

/// No rule reads it, so no save keeps it: it is wet again as soon as something strikes it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Drench { sides: Vec<Side>, /// Goes up whenever it is seen to be another.
    pub rev: u32 }

impl Drench {
    pub fn side(&self, tile: u32) -> Option<&Side> { self.sides.iter().find(|s| s.tile == tile) }
    /// So much water strikes the rock at a point, on the side it came from.
    pub(crate) fn struck(&mut self, f: &Floor, from: (f32, f32), at: V, (foot, lip): (f32, f32), much: f32) {
        let tile = f.idx(at.0, at.1) as u32;
        let i = match self.sides.iter().position(|s| s.tile == tile) {
            Some(i) => i,
            None if self.sides.len() < SIDES => { self.sides.push(Side { tile, foot, tall: (lip - foot).larger(1.), wet: [0.; COLS * ROWS] }); self.sides.len() - 1 }
            None => return,
        };
        let s = &mut self.sides[i];
        let row = ((at.2 - s.foot) / s.tall * ROWS as f32).floor();
        if row < 0. || row >= ROWS as f32 { return; }
        // Which way the side faces it came to: along that it lies.
        let along = if from.0 as i32 == at.0 as i32 { at.0 } else { at.1 };
        let col = ((along.fract() * COLS as f32) as usize).smaller(COLS - 1);
        let c = &mut s.wet[row as usize * COLS + col];
        *c = (*c + much * DRINKS).smaller(1.);
    }
    /// It runs down, the less there is of it the slower, and dries. To be asked for every `EVERY` steps.
    fn dries(&mut self) {
        let secs = DT * EVERY as f32;
        for s in &mut self.sides {
            for k in 0..COLS * ROWS {
                let goes = s.wet[k] * s.wet[k] * RUNS * secs;
                s.wet[k] = (s.wet[k] - goes - secs / DRIES).larger(0.);
                if let Some(under) = k.checked_sub(COLS) { s.wet[under] = (s.wet[under] + goes).smaller(1.); }
            }
        }
        self.sides.retain(|s| s.wet.iter().any(|w| *w > 0.));
        self.rev = self.rev.wrapping_add(1);
    }
}

impl World {
    pub(crate) fn drench_step(&mut self) {
        if !self.streams.beat().is_multiple_of(EVERY) { return; }
        let mut d = std::mem::take(&mut self.streams.drench);
        // It has run down there for ever when somebody first comes by.
        let first = d.rev == 0;
        for (l, now) in self.streams.falls.iter().filter_map(|l| Some((l, self.streams.spate.flows(l)?))) {
            let secs = DT * EVERY as f32;
            // Round the end of the edge it creeps a little way to the side.
            for (k, share) in [(-0.75, CREEPS), (-0.25, 1.), (0.25, 1.), (0.75, CREEPS)] {
                let at = V(l.x - l.dir.0 * 0.5 + l.dir.1 * k, l.y - l.dir.1 * 0.5 + l.dir.0 * k, l.lip - 0.05);
                d.struck(&self.floor, (at.0 + l.dir.0, at.1 + l.dir.1), at, (l.foot, l.lip), now * share * CLINGS * secs);
            }
        }
        if first { for s in &mut d.sides { s.wet = [CLUNG; COLS * ROWS]; } }
        if !d.sides.is_empty() { d.dries(); }
        self.streams.drench = d;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rock_is_wet_where_it_is_struck_and_dries_from_above() {
        let w = World::lab(1);
        let mut d = Drench::default();
        for _ in 0..40 { d.struck(&w.floor, (3.2, 2.5), V(3.2, 1.9, 2.2), (0., 4.), 0.1); }
        let wet = |d: &Drench| -> Vec<f32> { (0..ROWS).map(|r| d.sides.first().map_or(0., |s| s.wet[r * COLS])).collect() };
        let row = 4;
        assert!(wet(&d)[row] > 0.9 && wet(&d)[row + 1] == 0. && d.sides[0].wet[row * COLS + 1] == 0.);
        for _ in 0..(4. / DT) as u32 / EVERY { d.dries(); }
        assert!(wet(&d)[row] < 0.5 && wet(&d)[row - 1] > 0.1 && wet(&d)[row + 1] == 0., "{:?}", wet(&d));
        for _ in 0..(3. * DRIES / DT) as u32 / EVERY { d.dries(); }
        assert!(d.sides.is_empty());
    }
}
