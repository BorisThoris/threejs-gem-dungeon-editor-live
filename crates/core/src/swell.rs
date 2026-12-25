//! The surface of running water where something disturbs it: how high it stands over its level in every cell, and how much air is in
//! it there. What strikes it pushes it down, and that runs out from there in waves, which turn back at a shore or a stone and die by
//! and by. Water that is broken takes air in: foam, which goes where the current carries it, gathers where that ends, and bursts.
//!
//! Where it runs the current carries all of that along, heaps it up before whatever is in its way, and breaks up into eddies, the
//! faster the more. It is kept only for water that runs or that something falls into, and only round whoever is there to see it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::state::*;
use crate::tuning::{DT, swell::*, wet::CELLS};

/// A piece of the floor in cells, `CELLS` to a tile. No rule reads it, so no save keeps it: it is made anew from what comes down.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Swell { pub x: i32, pub y: i32, pub w: i32, pub h: i32, /// Which way the water went when this was laid out.
    of: u32, /// Round where, how often it has come out another, and a count of its own for what no two eddies have in common.
    mid: (i32, i32), pub laid: u32, n: u32, /// How far over its level the water stands, and how fast that grows.
    pub up: Vec<f32>, v: Vec<f32>, /// How much of what one sees there is air, 0 to 1.
    pub foam: Vec<f32>, /// Which way what floats there goes, in tiles a second; nothing where it is dry.
    way: Vec<Option<(f32, f32)>>, /// Which of them are wet, and of the four beside each which: west, east, north, south.
    wet: Vec<(u32, [bool; 4])> }

impl Swell {
    /// One wake, in tiles across. Unlike a river this never grows to match the body of water.
    pub const STILL: i32 = 9;
    fn cell(&self, x: f32, y: f32) -> Option<usize> {
        let (a, b) = ((x * CELLS as f32).floor() as i32 - self.x, (y * CELLS as f32).floor() as i32 - self.y);
        if a < 0 || b < 0 || a >= self.w || b >= self.h { return None; }
        let i = (b * self.w + a) as usize;
        self.way[i].is_some().then_some(i)
    }
    /// How far over its level it stands at a point, and how much foam is there.
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) { self.cell(x, y).map_or((0., 0.), |i| (self.up[i], self.foam[i])) }
    /// The same of a cell of the floor, if water runs there.
    pub fn cell_at(&self, a: i32, b: i32) -> Option<(f32, f32)> {
        let (a, b) = (a - self.x, b - self.y);
        if a < 0 || b < 0 || a >= self.w || b >= self.h { return None; }
        let i = (b * self.w + a) as usize;
        self.way[i].map(|_| (self.up[i], self.foam[i]))
    }
    /// Every wet cell, and whether there is another beside it: west, east, north, south.
    pub fn wet(&self) -> &[(u32, [bool; 4])] { &self.wet }
    /// How far off a point is from it.
    pub fn off(&self, x: f32, y: f32) -> f32 {
        let one = |v: f32, from: i32, long: i32| { let (a, b) = (from as f32 / CELLS as f32, (from + long) as f32 / CELLS as f32); (a - v).larger(v - b).larger(0.) };
        one(x, self.x, self.w).hypotenuse(one(y, self.y, self.h))
    }
    /// Whether that tile is kept here.
    pub fn has(&self, x: i32, y: i32) -> bool {
        (0..CELLS).any(|dy| (0..CELLS).any(|dx| self.cell_at(x * CELLS + dx, y * CELLS + dy).is_some()))
    }
    /// So much water comes down there so fast.
    pub(crate) fn struck(&mut self, x: f32, y: f32, much: f32, hard: f32) {
        let Some(i) = self.cell(x, y) else { return };
        // It makes a dent three cells wide, and what it pushes away there stands up in a ring round that: none is made or lost.
        let (w, push) = (self.w, 3. * (much * hard * PRESSED).smaller(MOST_V));
        let (a, b) = (i as i32 % w, i as i32 / w);
        let (mut dent, mut ring): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
        for dy in -2..=2i32 { for dx in -2..=2i32 {
            if a + dx < 0 || a + dx >= w || b + dy < 0 || b + dy >= self.h { continue; }
            let j = ((b + dy) * w + a + dx) as usize;
            if self.way[j].is_some() { if dx.abs() < 2 && dy.abs() < 2 { dent.push(j) } else { ring.push(j) } }
        } }
        if !ring.is_empty() {
            for j in &dent { self.v[*j] -= push / dent.len() as f32; }
            for j in &ring { self.v[*j] += push / ring.len() as f32; }
        }
        self.foam[i] = (self.foam[i] + much * hard * hard * AIRED).smaller(1.);
    }
    /// Somebody goes through it: it heaps up before them, and they leave some foam.
    pub(crate) fn waded(&mut self, x: f32, y: f32, v: (f32, f32), r: f32) {
        let fast = v.0.hypotenuse(v.1);
        if fast < 0.3 { return; }
        let (ox, oy) = (v.0 / fast * r, v.1 / fast * r);
        if let Some(i) = self.cell(x + ox, y + oy) { self.v[i] = (self.v[i] + fast * WADES).smaller(MOST_V); }
        if let Some(i) = self.cell(x - ox, y - oy) { self.v[i] = (self.v[i] - fast * WADES).larger(-MOST_V); self.foam[i] = (self.foam[i] + fast * WADES_FOAM).smaller(1.); }
    }
    /// What is wet, and what of that is one water with the next: over a step in it no wave goes. For `step` and `drifts`, which run for nothing else.
    fn sorted(mut self, level: Option<&[f32]>) -> Swell {
        let (w, h) = (self.w, self.h);
        let wet = |a: i32, b: i32| a >= 0 && b >= 0 && a < w && b < h && self.way[(b * w + a) as usize].is_some();
        self.wet = (0..w * h).filter(|i| wet(i % w, i / w)).map(|i| { let (a, b) = (i % w, i / w); (i as u32, [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(da, db)| wet(a + da, b + db) && level.is_none_or(|z| (z[((b + db) * w + a + da) as usize] - z[i as usize]).abs() < STEPS))) }).collect();
        self
    }
    /// One local patch of standing water. Use the same cells and reflecting shores as a fall,
    /// but leave the stream's current, foam and its own patch alone.
    pub fn standing(w: &World, x: i32, y: i32) -> Self {
        let side = Self::STILL * CELLS;
        let n = (side * side) as usize;
        let mut s = Self { x: x * CELLS, y: y * CELLS, w: side, h: side, up: vec![0.; n], v: vec![0.; n], foam: vec![0.; n], way: vec![None; n], ..Self::default() };
        s.refresh(w);
        s
    }
    /// Recheck shores when the water freezes or drains. A change elsewhere must
    /// neither reset a wave nor rebuild its neighbour list.
    pub fn refresh(&mut self, w: &World) {
        let mut changed = false;
        for i in 0..self.w * self.h {
            let (a, b) = (self.x + i % self.w, self.y + i / self.w);
            let (x, y) = ((a as f32 + 0.5) / CELLS as f32, (b as f32 + 0.5) / CELLS as f32);
            let wet = w.standing_water(x, y);
            let i = i as usize;
            if wet != self.way[i].is_some() {
                changed = true;
                self.way[i] = wet.then_some((0., 0.));
                (self.up[i], self.v[i], self.foam[i]) = (0., 0., 0.);
            }
        }
        if changed { *self = std::mem::take(self).sorted(None); }
    }
    /// Push down at the point of contact and up immediately beside it. Both sides
    /// receive the same impulse, including at a bank. Never jump a dry cell.
    pub fn disturb(&mut self, x: f32, y: f32, speed: f32) {
        let Some(i) = self.cell(x, y) else { return };
        let (a, b) = (i as i32 % self.w, i as i32 / self.w);
        let mut next = [0; 4];
        let mut n = 0;
        for (u, v) in [(a - 1, b), (a + 1, b), (a, b - 1), (a, b + 1)] {
            if u < 0 || v < 0 || u >= self.w || v >= self.h { continue; }
            let j = (v * self.w + u) as usize;
            if self.way[j].is_some() { next[n] = j; n += 1; }
        }
        if n == 0 { return; }
        let mut push = speed.smaller(MOST_V + self.v[i]);
        for &j in &next[..n] { push = push.smaller((MOST_V - self.v[j]) * n as f32); }
        if push <= 0. { return; }
        self.v[i] -= push;
        for &j in &next[..n] { self.v[j] += push / n as f32; }
    }
    /// Advance the wet cells by one fixed simulation step.
    pub fn step(&mut self) { self.step_for(DT); }

    fn step_for(&mut self, secs: f32) {
        let w = self.w as usize;
        // A shore, a stone, the edge of the piece: there the next cell stands as high as this one, and it turns back.
        for (i, by) in &self.wet {
            let i = *i as usize;
            let (up, mut pull) = (self.up[i], 0.);
            if by[0] { pull += self.up[i - 1] - up; }
            if by[1] { pull += self.up[i + 1] - up; }
            if by[2] { pull += self.up[i - w] - up; }
            if by[3] { pull += self.up[i + w] - up; }
            self.v[i] = (self.v[i] + (pull * STIFF - up * LEVELS) * secs) * (1. - DIES * secs);
        }
        for (i, _) in &self.wet { let i = *i as usize; self.up[i] = (self.up[i] + self.v[i] * secs).clamp(-HIGHEST, HIGHEST); }
    }
    /// What running water does by itself: it heaps up where something stands in its way and sinks behind that, is all eddies where it
    /// is fast, and takes air in there.
    fn runs(&mut self, secs: f32) {
        for (i, by) in &self.wet {
            let i = *i as usize;
            let Some(v) = self.way[i] else { continue };
            let fast = v.0 * v.0 + v.1 * v.1;
            if fast < STILL { continue; }
            // A bank displaces water from the cell alongside it. The edge of the patch is open water.
            let w = self.w as usize;
            let (a, b) = (i % w, i / w);
            let banks = [a > 0, a + 1 < w, b > 0, b + 1 < self.h as usize];
            let across = [i + 1, i.wrapping_sub(1), i + w, i.wrapping_sub(w)];
            let mut breaks = 0.;
            for (k, push) in [-v.0, v.0, -v.1, v.1].into_iter().enumerate() {
                if by[k] || !banks[k] { continue; }
                if by[k ^ 1] {
                    let moved = push * HEAPS * secs;
                    self.v[i] += moved;
                    self.v[across[k]] -= moved;
                }
                breaks += push.larger(0.);
            }
            if breaks > 0. { self.foam[i] = (self.foam[i] + breaks * BREAKS * secs).smaller(1.); }
            if fast > AIRS_FROM { self.foam[i] = (self.foam[i] + (fast - AIRS_FROM) * AIRS * secs).smaller(1.); }
        }
        for _ in 0..self.wet.len() / EDDIES {
            self.n = self.n.wrapping_add(1);
            let (i, by) = self.wet[(crate::wet::whim(self.n) * self.wet.len() as f32) as usize];
            let i = i as usize;
            let Some(v) = self.way[i].filter(|_| by[1]) else { continue };
            // What goes down here comes up beside it.
            let k = (v.0 * v.0 + v.1 * v.1).smaller(FASTEST) * STIRS * (crate::wet::whim(self.n ^ 0x5bd1) - 0.5);
            self.v[i] += k;
            self.v[i + 1] -= k;
        }
    }
    /// Foam goes with the water, and spreads and bursts. It does not leave the water, so it gathers at a shore.
    fn drifts(&mut self) {
        let w = self.w as usize;
        let secs = DT * FOAM_EVERY as f32;
        let (mut now, mut high) = (vec![0f32; self.foam.len()], vec![0f32; self.foam.len()]);
        for (i, by) in &self.wet {
            let i = *i as usize;
            let (Some(v), much) = (self.way[i], self.foam[i]) else { continue };
            // A wave is carried along like all else that is on it.
            let (x, y) = (v.0 * secs * CELLS as f32, v.1 * secs * CELLS as f32);
            let up = self.up[i];
            high[i] += up;
            if up != 0. {
                for (over, there, j) in [(-x, by[0], i.wrapping_sub(1)), (x, by[1], i + 1), (-y, by[2], i.wrapping_sub(w)), (y, by[3], i + w)] {
                    if there && over > 0. { let goes = up * over.smaller(0.3); high[j] += goes; high[i] -= goes; }
                }
            }
            if much < 1e-5 { continue; }
            // Where it lies thick it pushes itself apart.
            let apart = (SPREADS + CROWDS * much * much) * secs;
            let much = much * (1. - secs / BURSTS);
            let mut left = much;
            // As much of it as the current takes over each side in that time, and a little to all of them.
            for (over, there, j) in [(-x, by[0], i.wrapping_sub(1)), (x, by[1], i + 1), (-y, by[2], i.wrapping_sub(w)), (y, by[3], i + w)] {
                if there { let goes = much * (over.clamp(0., 0.3) + apart); now[j] += goes; left -= goes; }
            }
            now[i] += left.larger(0.);
        }
        for (f, n) in self.foam.iter_mut().zip(now) { *f = n.smaller(1.); }
        self.up = high;
    }
}

impl World {
    /// The fixed simulation step. A renderer may draw it several times or miss a step.
    pub fn swell_tick(&self) -> u32 { self.sim.beat }

    /// The exposed surface can be a whole basin or just a puddle in a single cell.
    /// A film of another liquid, a lid of ice or a current has its own surface.
    pub fn standing_water(&self, x: f32, y: f32) -> bool {
        if !self.floor.inside(x.floor() as i32, y.floor() as i32) || self.streams.at(&self.floor, x, y).is_some() || self.frozen_over(x, y) { return false; }
        match self.pools.at(x, y) {
            Some((stuff, depth)) => stuff == gem_matter::Stuff::Water && depth > 0.,
            None => self.floor.tile(x, y) == crate::map::Tile::Water,
        }
    }

    /// Lays out the piece round whoever is there, and round falls they can see from there: where water has a way of its own.
    pub(crate) fn swell_lies(&mut self) {
        let f = &self.floor;
        let (px, py) = (self.player.x as i32, self.player.y as i32);
        let near = |x: i32, y: i32, ox: i32, oy: i32, r: i32| (x - ox).abs() <= r && (y - oy).abs() <= r;
        let lands: Vec<(i32, i32)> = self.streams.falls.iter().filter(|l| l.drop() > crate::tuning::stream::VEILS).map(|l| (l.lands().0 as i32, l.lands().1 as i32)).filter(|l| near(l.0, l.1, px, py, SEEN as i32 + AROUND)).collect();
        let tiles = || self.streams.reaches.iter().filter(|r| !r.top).map(|r| (r.at as i32 % f.w, r.at as i32 / f.w, r.z));
        let b = tiles().filter(|t| near(t.0, t.1, px, py, ROUND_ONE) || lands.iter().any(|l| near(t.0, t.1, l.0, l.1, AROUND)))
            .fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, t| [b[0].smaller(t.0), b[1].smaller(t.1), b[2].larger(t.0 + 1), b[3].larger(t.1 + 1)]);
        let was = std::mem::take(&mut self.streams.swell);
        let mut s = Swell { of: self.streams.rev, mid: (px, py), laid: was.laid, n: was.n, ..Swell::default() };
        if b[0] < b[2] {
            (s.x, s.y, s.w, s.h) = (b[0] * CELLS, b[1] * CELLS, (b[2] - b[0]) * CELLS, (b[3] - b[1]) * CELLS);
            let n = (s.w * s.h) as usize;
            (s.up, s.v, s.foam, s.way) = (vec![0.; n], vec![0.; n], vec![0.; n], vec![None; n]);
            let mut level = vec![0.; n];
            // What stands in it and does not run, a floe or a crust, is in its way like a stone.
            let stands: gem_matter::same::Seen<(i32, i32)> = self.pools.cells.iter().filter(|c| gem_matter::bank::runs(c.stuff) == 0.).map(|c| { let (x, y) = self.pools.spot(c.at); ((x * CELLS as f32).floor() as i32, (y * CELLS as f32).floor() as i32) }).collect();
            for (tx, ty, z) in tiles().filter(|t| (b[0]..b[2]).contains(&t.0) && (b[1]..b[3]).contains(&t.1)) {
                for k in 0..CELLS * CELLS {
                    let (cx, cy) = (tx * CELLS + k % CELLS, ty * CELLS + k / CELLS);
                    if stands.contains(&(cx, cy)) { continue; }
                    let (x, y) = ((cx as f32 + 0.5) / CELLS as f32, (cy as f32 + 0.5) / CELLS as f32);
                    let i = ((cy - s.y) * s.w + cx - s.x) as usize;
                    (s.way[i], level[i]) = (Some(self.current(x, y)), z);
                    if let Some(j) = was.cell(x, y) { (s.up[i], s.v[i], s.foam[i]) = (was.up[j], was.v[j], was.foam[j]); }
                }
            }
            s = s.sorted(Some(&level));
        }
        if (s.x, s.y, s.w, s.h) != (was.x, was.y, was.w, was.h) || s.wet != was.wet { s.laid = s.laid.wrapping_add(1); }
        self.streams.swell = s;
    }
    pub(crate) fn swell_step(&mut self) {
        if self.streams.reaches.is_empty() && self.streams.swell.w == 0 { return; }
        // Ice at a fall slows what goes away from it, and that changes by and by.
        let (s, p) = (&self.streams.swell, &self.player);
        if s.of != self.streams.rev || (p.x as i32 - s.mid.0).abs().larger((p.y as i32 - s.mid.1).abs()) > MOVES_ON || self.streams.beat().is_multiple_of(LAID_EVERY) { self.swell_lies(); }
        if self.streams.swell.w == 0 { return; }
        // For nobody it does not heave: no rule asks for it.
        if !self.anybody(|p| self.streams.swell.off(p.x, p.y) <= SEEN) { return; }
        let mut s = std::mem::take(&mut self.streams.swell);
        for (_, p) in self.everybody() {
            if p.z < self.floor.ground_at(p.x, p.y) + 0.3 { s.waded(p.x, p.y, (p.vx, p.vy), crate::tuning::PLAYER_R); }
        }
        for m in self.mobs.iter().filter(|m| !m.gone && m.h < 0.3) { s.waded(m.x, m.y, ((m.x - m.px) / DT, (m.y - m.py) / DT), m.girth()); }
        // Two steps at a time: that is as good, and half as dear.
        if self.streams.beat().is_multiple_of(FOAM_EVERY) { let secs = DT * FOAM_EVERY as f32; s.runs(secs); s.step_for(secs); s.drifts(); }
        self.streams.swell = s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A basin forty cells by twenty, with a stone in it and water that goes east.
    fn basin() -> Swell {
        let (w, h) = (40, 20);
        let n = (w * h) as usize;
        let dry = |i: i32| (18..22).contains(&(i % w)) && (8..12).contains(&(i / w));
        Swell { x: 0, y: 0, w, h, of: 0, up: vec![0.; n], v: vec![0.; n], foam: vec![0.; n], way: (0..w * h).map(|i| (!dry(i)).then_some((1., 0.))).collect(), ..Swell::default() }.sorted(None)
    }
    /// A blow makes a wave that gets to the far side, makes no water, goes round a stone, and dies.
    #[test]
    fn a_blow_runs_out_in_waves_and_dies() {
        let mut s = basin();
        s.struck(2.1, 2.6, 0.7, 14.);
        let mut far = 0f32;
        for _ in 0..360 { s.step(); far = far.larger(s.at(8.6, 2.6).0.abs()); }
        assert!(far > 0.001, "{far}: it does not get there");
        assert!(s.up.iter().sum::<f32>().abs() < 0.01, "it made water: {}", s.up.iter().sum::<f32>());
        assert_eq!(s.up[10 * 40 + 20], 0., "in the stone");
        for _ in 0..1200 { s.step(); }
        assert!(s.up.iter().all(|u| u.abs() < 0.001));
    }
    /// Foam goes with the water, gathers where that ends, is none the more for it, and bursts.
    #[test]
    fn foam_goes_along_and_bursts() {
        let mut s = basin();
        s.foam[4 * 40 + 6] = 1.;
        let sum = |s: &Swell| s.foam.iter().sum::<f32>();
        let mid = |s: &Swell| s.foam.iter().enumerate().map(|(i, f)| (i % 40) as f32 * f).sum::<f32>() / sum(s);
        for _ in 0..90 { s.drifts(); }
        let (much, at) = (sum(&s), mid(&s));
        assert!((9. ..22.).contains(&at), "it is at {at}");
        assert!(much < 0.5 && much > 0.35, "{much} of it after three seconds");
        for _ in 0..900 { s.drifts(); }
        assert!(sum(&s) < 0.01);
    }
    #[test]
    fn water_runs_out_of_the_patch_without_breaking() {
        let mut s = basin();
        s.way.fill(Some((1., 0.)));
        s = s.sorted(None);
        s.runs(DT);
        assert!(s.foam.iter().all(|foam| *foam == 0.), "water broke against the edge of the patch");
    }

    /// Water that runs is never at rest, and heaps up before a stone and not behind it; it makes no more of itself for that.
    #[test]
    fn a_current_heaps_up_before_a_stone() {
        let mut s = basin();
        for w in s.way.iter_mut().flatten() { *w = (2., 0.); }
        let (mut before, mut behind, mut most) = (0., 0., 0f32);
        for k in 0..900 { s.runs(DT * 2.); s.step_for(DT * 2.); s.drifts(); if k > 300 { before += s.up[10 * 40 + 17]; behind += s.up[10 * 40 + 22]; most = s.up.iter().fold(most, |a, u| a.larger(u.abs())); } }
        println!("{} before it, {} behind it, {most} at the most", before / 600., behind / 600.);
        assert!(before / 600. > 0.004 && before > behind + 2.4 && most < HIGHEST);
    }
}
