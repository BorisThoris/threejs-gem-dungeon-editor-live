//! Whoever cannot see. A noise is still the best they have (`minds::harks`), but one who hears nothing does not stand there for
//! ever: they go to where they last knew somebody to be and strike at that, feel about them, smell whoever stays too long in
//! one place, and go along the walls, and across from one to another. It is the same for all who have lost what they saw with;
//! how fast each goes, and how wide it is, is its own.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::nav::{self, FAR, clear};
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::minds::*;

/// What hangs in the air about somebody who stays where they are. A step or two away and it has to gather again; whoever
/// stands in water has none.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scent { at: (f32, f32), stayed: f32 }
crate::pack::pack!(Scent { at, stayed });
impl Scent {
    /// How far off it can be smelt.
    pub fn reach(&self) -> f32 { (self.stayed * SCENT_GROWS).smaller(SCENT_FAR) }
}

/// What one that cannot see has in mind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gropes {
    /// Where it last knew somebody to be, by whatever sense.
    pub knew: Option<(f32, f32)>,
    /// It has begun to search; when it may smell again.
    on: bool, sniffs_at: f32,
    /// The tile it is feeling its way to, and which way that lies; whether it has a wall at its hand, and where that began.
    to: Option<(i32, i32)>, way: usize, walls: bool, began: Option<(i32, i32, usize)>,
    /// Rounds it has made; tiles more until it lets go of the wall; for how long something has been in its way.
    rounds: u32, leaves: Option<u32>, balked: f32,
}
crate::pack::pack!(Gropes { knew, on, sniffs_at, to, way, walls, began, rounds, leaves, balked });
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Gropes {
    pub(crate) fn sane(&self, near: impl Fn(f32, f32) -> bool) -> bool {
        self.way < 4 && self.began.is_none_or(|b| b.2 < 4) && self.knew.is_none_or(|k| near(k.0, k.1)) && self.to.into_iter().chain(self.began.map(|b| (b.0, b.1))).all(|t| near(t.0 as f32, t.1 as f32))
    }
}

impl World {
    /// Once in a step.
    pub(crate) fn scent_step(&mut self) {
        let (x, y) = (self.player.x, self.player.y);
        let wet = self.wades(x, y);
        let s = &mut self.sim.scent;
        if wet || (x - s.at.0).hypotenuse(y - s.at.1) > SCENT_STAYS { *s = Scent { at: (x, y), stayed: 0. }; } else { s.stayed += DT; }
    }
    /// Somebody it can touch, or can smell from here.
    fn finds(&self, m: &mut Mob) -> Option<(f32, f32)> {
        let at = (self.player.x, self.player.y);
        let d = (at.0 - m.x).hypotenuse(at.1 - m.y);
        if d < m.girth() + FEELS_ROUND && clear(&self.floor, m.x, m.y, at.0, at.1, false) { return Some(at); }
        if self.time < m.wits.gropes.sniffs_at { return None; }
        m.wits.gropes.sniffs_at = self.time + SNIFFS;
        // It comes round corners and through doorways, as they would.
        let round = self.sim.to_player.at(m.x, m.y);
        (round != FAR && (round as f32).larger(d) < self.sim.scent.reach()).then_some(at)
    }
    /// It hears nothing. What it finds it takes as heard. `r`: how wide it is.
    pub(crate) fn searches(&mut self, m: &mut Mob, speed: f32, r: f32) {
        if !m.wits.gropes.on { m.wits.gropes.on = true; m.timer = m.timer.larger(SEARCHES); }
        if let Some(at) = self.finds(m) { (m.wits.heard, m.wits.gropes.knew) = (Some(at), None); return; }
        let Some(at) = m.wits.gropes.knew else { return self.along_walls(m, speed, r) };
        // There, or as near as it can come: a blow at that, whoever it may be.
        let wide = r > 0.35;
        let there = (at.0 - m.x).hypotenuse(at.1 - m.y) < if wide { m.girth() + 0.6 } else { m.reaches(m.best()).near * 0.9 };
        let goes = !there && if !wide { self.errand(m, at, speed) } else if crate::mobs::open_line(&self.floor, m.feet_at(), at, r, &self.sim.walk) { self.go(m, at, speed, r); true } else { false };
        if !goes { m.wits.gropes.knew = None; if there || wide { m.wits.heard = Some(at); } }
    }
    /// What it had to go by is used up. If there is nothing more, it searches again from here.
    pub(crate) fn gropes_anew(&self, m: &mut Mob) { m.wits.heard = None; m.wits.gropes = Gropes { sniffs_at: m.wits.gropes.sniffs_at, rounds: m.wits.gropes.rounds, ..Default::default() }; }

    /// Straight on to the nearest thing in the way, and then along that with one hand on it. Once round, it lets go and crosses
    /// over, each time from somewhere else, so that a pillar does not hold it for good.
    fn along_walls(&mut self, m: &mut Mob, speed: f32, r: f32) {
        let mut g = m.wits.gropes;
        let mid = |t: (i32, i32)| (t.0 as f32 + 0.5, t.1 as f32 + 0.5);
        if let Some(to) = g.to {
            let c = mid(to);
            let (was, off) = ((m.x, m.y), (c.0 - m.x).hypotenuse(c.1 - m.y));
            if off > 0.12 && g.balked < BALKED {
                self.go(m, c, speed, r);
                g.balked = if (m.x - was.0).hypotenuse(m.y - was.1) < speed * DT * 0.3 { g.balked + DT } else { 0. };
                m.wits.gropes = g;
                return;
            }
            // Somebody has put something there: another way, and no wall.
            if g.balked >= BALKED { (g.way, g.walls, g.began, g.leaves) = ((g.way + 1) % 4, false, None, None); }
        } else {
            let q = (m.face / std::f32::consts::FRAC_PI_2).round() as i32;
            g.way = q.rem_euclid(4) as usize;
        }
        g.balked = 0.;
        let here = (m.x.floor() as i32, m.y.floor() as i32);
        let next = |w: usize| (here.0 + WAYS[w].0, here.1 + WAYS[w].1);
        let free = |w: usize| { let c = mid(next(w)); !nav::bumps(&self.floor, c.0, c.1, r, &self.sim.walk) };
        let hand = if m.id.is_multiple_of(2) { 1 } else { 3 };
        let off = |w: usize| (w + 4 - hand) % 4;
        if g.walls {
            if g.began == Some((here.0, here.1, g.way)) && g.leaves.is_none() { g.rounds += 1; g.leaves = Some(g.rounds * 3 % 11); }
            match &mut g.leaves { Some(0) => { (g.way, g.walls, g.began, g.leaves) = (off(g.way), false, None, None); } Some(n) => *n -= 1, None => {} }
        }
        if !g.walls && !free(g.way) { (g.walls, g.way) = (true, off(g.way)); }
        let turns = if g.walls { [(g.way + hand) % 4, g.way, off(g.way), (g.way + 2) % 4] } else { [g.way; 4] };
        g.to = None;
        if let Some(w) = turns.into_iter().find(|w| free(*w)) {
            g.way = w;
            if g.walls && g.began.is_none() { g.began = Some((next(w).0, next(w).1, w)); }
            g.to = Some(next(w));
        } else { m.face += (self.time * 1.7 + m.id as f32).sine() * DT * 1.8; }
        m.wits.gropes = g;
    }
}
