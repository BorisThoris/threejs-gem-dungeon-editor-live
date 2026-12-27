//! Falling water in frost. Every tile's width of a fall has so much ice, which grows as that on a lake does (`lake::grown`), out of the
//! same cold: first where the sheet ends at the rock, and from ice inwards, and the slower the more water comes down there. What is
//! ice falls no more: `Fall::weighs` is of what still runs, and whoever is under it, the mist and the roar of it go by that.
//!
//! Where that ice is, is kept in cells, `ACROSS` a tile and `DOWN` from the lip to the foot. Water freezes on to what is cold already:
//! the rock at the lip and at the ends, what stands up from the foot, and ice. Warmth takes first what stands out most, a blow what is
//! at that height, and what then hangs on nothing comes down.
//!
//! Where it stands thick as high as a body nobody walks through, but it closes on nobody. When it goes, by warmth or by a blow, it goes
//! in icicles, and those fall as what they are: pieces of ice.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::stream::{Fall, Streams};
use crate::tuning::{DT, icefall::*, lake::{MOST, SKIN}, noise, sky::FREEZES, stream::VEILS};
use crate::wet::whim;
use gem_matter::{Figure, Stuff, V};

impl Fall {
    /// How much of it is ice, 0 to 1.
    pub fn frozen(&self) -> f32 { (self.ice / WHOLE).smaller(1.) }
    /// How many rows from the foot up are in the way of a body.
    fn low(&self) -> usize { ((BODY / (self.drop() / DOWN as f32).larger(0.05)).ceil() as usize).clamp(1, DOWN) }
    fn shut(&self) -> bool {
        if self.drop() <= VEILS { return false; }
        let low = self.low() * ACROSS;
        self.cells[CELLS - low..].iter().map(|c| *c as f32).sum::<f32>() * LAYER >= SHUTS * WHOLE * low as f32
    }
    /// How much room water has at the narrowest part of a column, from the left of the sheet.
    pub(crate) fn open(&self, col: usize) -> f32 {
        let thick = self.cells.iter().skip(col).step_by(ACROSS).copied().max().unwrap_or(0);
        (1. - thick as f32 * LAYER / WHOLE).larger(0.)
    }
    /// The saved thickness can differ from its packed cells by less than one step of one cell.
    pub(crate) fn ice_sane(&self) -> bool {
        let steps: u32 = self.cells.iter().map(|c| *c as u32).sum();
        let step = LAYER / CELLS as f32;
        (0. ..=MOST).contains(&self.ice) && (steps as f32 * step - self.ice).abs() <= step * 1.01
    }
    /// The share of its flow that can still go over the lip and through the ice below it.
    pub(crate) fn open_share(&self) -> f32 {
        if self.ice == 0. { return 1.; }
        (0..ACROSS).map(|c| self.open(c)).sum::<f32>() / ACROSS as f32
    }
    /// How much water still goes down the face, in tiles a second.
    pub(crate) fn runs(&self) -> f32 { self.much * self.open_share() }
}

impl Streams {
    /// Feet may not go where it stands.
    pub(crate) fn ways(&self, f: &Floor, walk: &mut [bool], thru: &mut [bool]) {
        for l in self.falls.iter().filter(|l| l.shut()) { let (x, y) = l.lands(); let i = f.idx(x, y); (walk[i], thru[i]) = (true, true); }
    }
}

impl World {
    /// The fall beside one, on that side of it.
    fn fall_beside(&self, l: &Fall, side: f32) -> Option<usize> { self.streams.falls.iter().position(|o| o.dir == l.dir && (o.x - l.x - l.dir.1 * side).hypotenuse(o.y - l.y + l.dir.0 * side) < 0.1 && (o.lip - l.lip).abs() < 0.3) }
    /// How far from still water it is, as a lake would count it: tiles from the end of the sheet, and the rush of it.
    fn fall_far(&self, k: usize) -> u8 {
        let mut in_ = u8::MAX;
        for side in [-1., 1.] {
            let (mut n, mut at) = (0, k);
            while let Some(o) = self.fall_beside(&self.streams.falls[at], side) { (n, at) = (n + 1, o); }
            in_ = in_.smaller(n);
        }
        (in_ as f32 + RUSHES * self.streams.falls[k].much).smaller(200.) as u8
    }
    /// As much ice as the weather there has been would have made.
    pub(crate) fn icefall_lay(&mut self) {
        if !self.sky.on || self.streams.falls.is_empty() { return; }
        let far: Vec<u8> = (0..self.streams.falls.len()).map(|k| self.fall_far(k)).collect();
        let thick = crate::lake::Lake::thick_by(&self.sky, far.iter().copied().max().unwrap_or(0));
        for (k, far) in far.into_iter().enumerate() { self.fall_ice_is(k, thick[far as usize], false); }
        self.sim.dirty = true;
    }
    pub(crate) fn icefall_step(&mut self) {
        if !self.sky.on || self.streams.falls.is_empty() { return; }
        let secs = TURN as f32 * DT;
        for k in 0..self.streams.falls.len() {
            if !(self.sim.beat + k as u32).is_multiple_of(TURN) { continue; }
            let l = self.streams.falls[k];
            let (x, y) = l.lands();
            let warm = self.about(x, y);
            if l.ice == 0. && warm > FREEZES { continue; }
            let sides = [-1., 1.].map(|s| self.fall_beside(&l, s));
            let holds = l.ice > 0. || sides.iter().any(|o| o.is_none_or(|o| self.streams.falls[o].ice > SKIN));
            if !holds { continue; }
            let ice = crate::lake::grown(l.ice, self.fall_far(k), warm, secs);
            // It does not close where somebody is.
            let met = !l.shut() && self.fall_met(x, y);
            self.fall_ice_is(k, ice, ice > l.ice && met);
            if met { self.fall_parts(k); }
            // What it loses comes off in pieces, one for so much.
            if ice < l.ice && (ice / SHEDS).ceil() < (l.ice / SHEDS).ceil() { self.icicle(k, false); }
            if ice < l.ice && self.fall_hangs(k) { self.icicle(k, false); }
        }
    }
    fn fall_met(&self, x: f32, y: f32) -> bool {
        let near = |a: f32, b: f32, r: f32| (a - x.floor() - 0.5).abs().larger((b - y.floor() - 0.5).abs()) < 0.55 + r;
        self.anybody(|p| near(p.x, p.y, crate::tuning::PLAYER_R)) || self.mobs.iter().any(|m| !m.gone && near(m.x, m.y, m.girth()))
    }
    /// How cold a cell is held from each side: by the rock at the lip and at the ends, by what the foot stands on, and by ice.
    fn fall_holds(&self, k: usize, c: usize, sides: [Option<usize>; 2]) -> [bool; 4] {
        let l = &self.streams.falls[k];
        let (row, col) = (c / ACROSS, c % ACROSS);
        let at = |row: usize, col: usize| l.cells[row * ACROSS + col] >= HOLDS;
        let over = |side: usize, col: usize| sides[side].is_none_or(|o| self.streams.falls[o].cells[row * ACROSS + col] >= HOLDS);
        [row == 0 || at(row - 1, col), row + 1 == DOWN || at(row + 1, col),
            if col == 0 { over(0, ACROSS - 1) } else { at(row, col - 1) }, if col + 1 == ACROSS { over(1, 0) } else { at(row, col + 1) }]
    }
    /// There is so much ice on it from now on: it freezes and melts cell by cell until that is so. `met`: somebody stands under it,
    /// and as high as they are nothing closes.
    pub(crate) fn fall_ice_is(&mut self, k: usize, ice: f32, met: bool) {
        let sides = [-1., 1.].map(|s| self.fall_beside(&self.streams.falls[k], s));
        let l = self.streams.falls[k];
        let ice = ice.clamp(0., MOST);
        let to = (ice / LAYER * CELLS as f32 + 0.001) as u32;
        let mut sum: u32 = l.cells.iter().map(|c| *c as u32).sum();
        let free = if met { CELLS - l.low() * ACROSS } else { CELLS };
        while sum < to {
            // Whatever is open closes before anything gets thicker than that.
            let most = if self.streams.falls[k].cells[..free].iter().any(|c| *c < COVERS) { COVERS } else { u8::MAX };
            let next = (0..free).filter(|c| self.streams.falls[k].cells[*c] < most && self.fall_holds(k, *c, sides).contains(&true))
                .max_by_key(|c| (whim((k * 8191 + *c * 127) as u32 + sum) * 4096.) as i32 + self.fall_holds(k, *c, sides).iter().filter(|h| **h).count() as i32 * 1024);
            let Some(c) = next else { break };
            self.streams.falls[k].cells[c] += 1;
            sum += 1;
        }
        while sum > to {
            let next = (0..CELLS).filter(|c| self.streams.falls[k].cells[*c] > 0)
                .min_by_key(|c| (whim((k * 8191 + *c * 127) as u32 + sum) * 1024.) as i32 + self.fall_holds(k, *c, sides).iter().filter(|h| **h).count() as i32 * 1024);
            let Some(c) = next else { break };
            self.streams.falls[k].cells[c] -= 1;
            sum -= 1;
        }
        // Where nothing could freeze there is none; what is less than a step is owed.
        self.streams.falls[k].ice = if sum < to { sum as f32 * LAYER / CELLS as f32 } else { ice };
        if self.streams.falls[k].shut() != l.shut() { self.sim.dirty = true; }
    }
    /// Whoever stands there breaks what thin ice has formed about them.
    fn fall_parts(&mut self, k: usize) {
        let l = &mut self.streams.falls[k];
        let low = CELLS - l.low() * ACROSS;
        let gone: u32 = l.cells[low..].iter().map(|c| *c as u32).sum();
        l.cells[low..].fill(0);
        l.ice = (l.ice - gone as f32 * LAYER / CELLS as f32).larger(0.);
    }
    /// What of it hangs on nothing any more comes down: neither from the lip, nor from the ends or the ice beside, nor stands on the
    /// foot. Says whether anything did.
    fn fall_hangs(&mut self, k: usize) -> bool {
        let sides = [-1., 1.].map(|s| self.fall_beside(&self.streams.falls[k], s));
        let l = self.streams.falls[k];
        let beside = |side: usize, c: usize| sides[side].is_none_or(|o| self.streams.falls[o].cells[c] > 0);
        let mut held = [false; CELLS];
        let mut next: Vec<usize> = (0..CELLS).filter(|c| l.cells[*c] > 0 && (*c < ACROSS || *c >= CELLS - ACROSS || c % ACROSS == 0 && beside(0, c + ACROSS - 1) || c % ACROSS == ACROSS - 1 && beside(1, c + 1 - ACROSS))).collect();
        while let Some(c) = next.pop() {
            if std::mem::replace(&mut held[c], true) { continue; }
            let col = c % ACROSS;
            for (there, o) in [(c >= ACROSS, c.wrapping_sub(ACROSS)), (c + ACROSS < CELLS, c + ACROSS), (col > 0, c.wrapping_sub(1)), (col + 1 < ACROSS, c + 1)] {
                if there && l.cells[o] > 0 && !held[o] { next.push(o); }
            }
        }
        let gone: u32 = (0..CELLS).filter(|c| !held[*c]).map(|c| l.cells[c] as u32).sum();
        if gone == 0 { return false; }
        let l = &mut self.streams.falls[k];
        for c in 0..CELLS { if !held[c] { l.cells[c] = 0; } }
        l.ice = (l.ice - gone as f32 * LAYER / CELLS as f32).larger(0.);
        self.sim.dirty = true;
        true
    }
    /// Something strikes it, `r` round a point. Says whether there was any ice.
    pub(crate) fn icefall_struck(&mut self, x: f32, y: f32, r: f32) -> bool {
        let hit: Vec<usize> = (0..self.streams.falls.len()).filter(|k| { let l = &self.streams.falls[*k]; let (a, b) = l.lands(); l.ice > SKIN && ((a - x).abs().larger((b - y).abs()) < 0.75 || (a - x).hypotenuse(b - y) < r) }).collect();
        for &k in &hit {
            // It takes what is at that height, the nearest first.
            let l = &mut self.streams.falls[k];
            let (row, was) = (DOWN as f32 - (HITS * DOWN as f32 / l.drop().larger(0.1)).smaller(DOWN as f32), l.shut());
            let mut near: Vec<usize> = (0..CELLS).filter(|c| l.cells[*c] > 0).collect();
            near.sort_by_key(|c| (((*c / ACROSS) as f32 + 0.5 - row).abs() * 64.) as i32);
            let mut left = (BLOW * r.larger(0.3)) as u32;
            for c in near { let n = left.smaller(l.cells[c] as u32); l.cells[c] -= n as u8; left -= n; l.ice = (l.ice - n as f32 * LAYER / CELLS as f32).larger(0.); }
            if l.shut() != was { self.sim.dirty = true; }
            self.icicle(k, true);
            if self.fall_hangs(k) { self.icicle(k, true); }
        }
        if let Some(&k) = hit.first() { let (x, y) = self.streams.falls[k].lands(); self.emit(Ev::IceBreaks, x, y, 12. * hit.len() as f32); self.noise(x, y, noise::SPLASH, true); }
        !hit.is_empty()
    }
    /// A piece of it comes down from the edge. It costs whoever struck it nothing.
    fn icicle(&mut self, k: usize, theirs: bool) {
        let l = self.streams.falls[k];
        let (x, y) = l.lands();
        if l.drop() < VEILS || !self.anybody(|p| (x - p.x).hypotenuse(y - p.y) <= SEEN) || self.lost.iter().filter(|p| p.figure == Figure::Pillar && p.shard.as_ref().is_some_and(|s| s.of == Stuff::Ice)).count() >= LIE { return; }
        let mut d = Rng::named(self.seed ^ self.sim.beat.wrapping_mul(0x9e37_79b1) ^ k as u32, "icicle");
        let off = d.between(-0.35, 0.35);
        let (long, wide) = (d.between(0.6, 1.1), d.between(0.09, 0.14));
        // From not so high that nobody could get out of its way who heard it crack.
        let high = (l.lip - long - 0.2).smaller(l.foot + FROM) - self.floor.ground_at(x, y);
        let (vx, vy) = (l.dir.0 * 0.25, l.dir.1 * 0.25);
        self.events.push(Event { kind: Ev::Groan, x, y, h: high, n: Stuff::Ice as usize as f32 + 0.8, ..Default::default() });
        let at = V(x + l.dir.1 * off, y - l.dir.0 * off, high.larger(0.1));
        let spin = V(d.between(-0.4, 0.4), d.between(-0.4, 0.4), d.between(-1., 1.));
        let fell = self.block_falls(Figure::Pillar, at, 0., Stuff::Ice, |q| q.2 <= long && q.0.hypotenuse(q.1) <= 0.03 + wide * q.2 / long, V(vx, vy, 0.), spin);
        if let Some(p) = fell { self.shard_brittle(p, theirs); }
    }
}
