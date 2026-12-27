//! What grows on a floor goes up the wall it grows against, cell by cell (`faces.rs`): from the thick of it at the foot, as high as that and
//! the damp of the wall let it. Up there it is what it is below: a blade takes it off, fire runs up it and leaves soot, and frost
//! kills it. What has been cut off from the ground withers, and what goes with a stone goes with it. Under it a wall stays damp.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::SIDES;
use crate::ether::Grain;
use crate::faces::{Spot, there};
use crate::sim::angle_gap;
use crate::state::*;
use crate::traces::Trace;
use crate::tuning::{climbs::*, growth::{CUTS, FROST_KILLS, THICKENS}, seeps::RIMED, wet::CELLS};
use gem_matter::{Meet, Stuff, meet};

/// Whether fire takes it.
fn burns(s: Stuff) -> bool { meet(s, Stuff::Ember) == Some((Meet::Light, true)) }
/// How high it gets over a foot so thick, on a wall so damp. What does not live on water finds nothing up there.
fn climbs(s: Stuff, deep: f32, damp: f32, whim: f32) -> f32 {
    let lives = if meet(s, Stuff::Water) == Some((Meet::Feed, true)) { DRY + (1. - DRY) * damp } else { DRY / 2. };
    UP * deep * lives * (0.6 + 0.8 * whim)
}

impl World {
    /// What grows on the face of a wall at a height in the world, and how thick. `side` and `along` as in `face_level`.
    pub fn climbing(&self, at: (i32, i32), side: usize, along: f32, z: f32) -> Option<(Stuff, f32)> { self.traces.faces.green.get(&self.face_spot(at, side, along, z)).map(|g| (g.0, g.1 as f32 / 255.)) }

    /// All that grows on the floor is taken off it.
    pub fn lab_mow(&mut self) { for at in self.growth.cells.iter().map(|c| c.at).collect::<Vec<_>>() { self.growth.lift(at, 1.); } }
    /// What had climbed there before anybody came.
    pub(crate) fn climbs_lay(&mut self) { for k in 0..self.growth.cells.len() { self.climbs_from(k, 1e9); } }
    /// A part of all that grows at the foot of a wall, `secs` after it had its last turn.
    pub(crate) fn climbs_step(&mut self, k: usize, slices: usize, secs: f32) {
        for i in (k..self.growth.cells.len()).step_by(slices) { self.climbs_from(i, secs); }
        if k == 0 { self.climbs_fade(secs); }
    }
    /// One cell of the floor sends what it has up the walls it lies against.
    fn climbs_from(&mut self, i: usize, secs: f32) {
        let c = self.growth.cells[i];
        let (whim, w) = (crate::wet::whim(c.at ^ 0x51), self.floor.w);
        let mut to: Vec<(Spot, u8)> = vec![];
        for (foot, ground, top) in self.faces_beside(c.at) {
            let at = (foot.tile as i32 % w, foot.tile as i32 / w);
            let of = self.floor.faced(foot.tile as usize);
            let (mut under, along) = (c.deep, (foot.along as f32 + 0.5) / CELLS as f32);
            for up in foot.up..(top * CELLS as f32).ceil() as i16 {
                let high = (up as f32 / CELLS as f32 - ground).larger(0.);
                let is = self.traces.faces.green.get(&Spot { up, ..foot }).copied();
                // Two never grow through each other, and a step up needs something to stand on.
                if under < STANDS || is.is_some_and(|g| g.0 != c.stuff) { break; }
                let damp = self.face_damp(of, at, foot.side as usize, along, high + ground).over(of);
                let much = c.deep * (1. - high / climbs(c.stuff, c.deep, damp, whim).larger(0.01));
                if much <= 0. { break; }
                let is = is.map_or(0, |g| g.1);
                let much = (much * 255.).smaller(is as f32 + (THICKENS * secs * 255.).larger(1.)) as u8;
                if much > is && self.traces.faces.level(Trace::Rime, Spot { up, ..foot }) < RIMED { to.push((Spot { up, ..foot }, much)); }
                under = much.larger(is) as f32 / 255.;
            }
        }
        for (s, much) in to { if there(&self.floor, s) { self.traces.faces.greens(s, c.stuff, much); } }
    }
    /// Frost kills it, and so does having nothing under it.
    fn climbs_fade(&mut self, secs: f32) {
        if self.traces.faces.green.is_empty() { return; }
        let all: Vec<(Spot, Stuff, u8)> = self.traces.faces.green.iter().map(|(s, g)| (*s, g.0, g.1)).collect();
        for (s, stuff, much) in all {
            let (x, y) = (s.tile as i32 % self.floor.w, s.tile as i32 / self.floor.w);
            let d = SIDES[s.side as usize];
            // The cell of the floor before it.
            let near = |c: i32, d: i32| c as f32 + if d == 0 { (s.along as f32 + 0.5) / CELLS as f32 } else { 0.5 + d as f32 * 0.6 };
            let (fx, fy) = (near(x, d.0), near(y, d.1));
            let foot = (self.floor.ground_at(fx, fy) * CELLS as f32).floor() as i16;
            let held = if s.up <= foot { self.growth.at(fx, fy).is_some_and(|g| g.0 == stuff) } else { self.traces.faces.green.get(&Spot { up: s.up - 1, ..s }).is_some_and(|g| g.0 == stuff) };
            let cold = self.traces.faces.level(Trace::Rime, s) >= RIMED;
            let by = if cold { FROST_KILLS } else if held { 0. } else { CUT_OFF };
            let gone = !there(&self.floor, s) || self.floor.tiles[s.tile as usize].open();
            if gone || by > 0. { self.traces.faces.thins(s, if gone { 255 } else { ((by * secs * 255.).clamp(1., 255.) as u8).smaller(much) }); }
        }
    }
    /// A blade goes along a wall: what grew within its reach comes down. How many cells of it.
    pub(crate) fn climbs_cut(&mut self, reach: f32, arc: f32) -> usize {
        if self.traces.faces.green.is_empty() { return 0; }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let at = (x, y, self.floor.ground_at(x, y) + HAND);
        let mut cut = 0;
        for (s, _) in self.floor.faces_about(at, reach.smaller(CUTS), 1., 0.) {
            let Some((stuff, _)) = self.traces.faces.green.get(&s).copied() else { continue };
            let p = self.floor.spot_at(s);
            if angle_gap((p.1 - y).arctangent2(p.0 - x), face) > arc { continue; }
            self.traces.faces.thins(s, 255);
            cut += 1;
            let d = SIDES[s.side as usize];
            if cut % 2 == 0 && let Some(g) = stuff.row().grows { let (gx, gy) = (p.0 + d.0 as f32 * 0.06, p.1 + d.1 as f32 * 0.06); self.free(Grain::dust(gx, gy, p.2, (d.0 as f32 * 0.5, d.1 as f32 * 0.5, 0.4), stuff, g.rgb)); }
        }
        cut
    }
}
impl crate::faces::Faces {
    /// Fire has got at a cell: what burns there is gone. Whether anything was.
    pub(crate) fn sears(&mut self, s: Spot) -> bool { if self.green.get(&s).is_some_and(|g| burns(g.0)) { self.thins(s, 255); true } else { false } }
}
