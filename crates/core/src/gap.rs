//! What the Crown Warden stands on. It is the stopper on a gap that was there before there was anything else, and ether that has
//! never been anything comes up out of it. When it lies, the floor under it goes, by the rule of all thin ground, and one looks
//! down. There is no floor below that one: nobody falls, and nothing that goes down it is seen again.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ground::GOING;
use crate::map::*;
use crate::state::*;
use crate::tuning::{FLOORS, crown::{GAP, GAP_CLEAR, GAP_DEEP, GAP_OFF}};

impl Floor {
    /// There is nothing under this tile, and so nothing to be seen of it but the edge.
    pub fn bottomless(&self, i: usize) -> bool { self.depth > FLOORS && self.ground[i] < -GAP_DEEP / 2. }
}

impl World {
    /// Whether this is the floor with nothing under it.
    pub fn over_the_gap(&self) -> bool { self.depth > FLOORS }
    /// Where there is no floor any more, and what has no name yet comes up.
    pub fn gap(&self) -> impl Iterator<Item = (f32, f32)> + '_ { self.floor.things.iter().filter(|t| self.over_the_gap() && !t.gone && crate::ground::open(t)).map(|t| (t.x, t.y)) }
    /// The floor round there cracks, and is about to go: never under whoever looks on.
    pub(crate) fn gap_opens(&mut self, x: f32, y: f32) {
        let (f, p) = (&self.floor, &self.player);
        // Whoever stands where it lay has it open before them, to the side where there is most room: that of the middle of the chamber.
        let (mid, off) = ((f.w as f32 / 2., f.h as f32 / 2.), (x - p.x).hypotenuse(y - p.y));
        let (a, b) = if off > 0.3 { (x - p.x, y - p.y) } else { (mid.0 - p.x, mid.1 - p.y) };
        let k = GAP_CLEAR / a.hypotenuse(b).larger(0.1);
        let (x, y) = if off < GAP_CLEAR { (p.x + a * k, p.y + b * k) } else { (x, y) };
        let r = GAP.ceil() as i32;
        let at: Vec<(f32, f32)> = (-r..=r).flat_map(|b| (-r..=r).map(move |a| (x.floor() + a as f32 + 0.5, y.floor() + b as f32 + 0.5)))
            .filter(|q| (q.0 - x).hypotenuse(q.1 - y) < GAP && !self.anybody(|p| (q.0 - p.x).abs().larger((q.1 - p.y).abs()) <= GAP_OFF) && f.tile(q.0, q.1) == Tile::Floor).collect();
        for (x, y) in at {
            let room = self.floor.room_of(x, y).max(0) as usize;
            let t = self.floor.add_thing(ThingKind::Slab, x, y, room);
            (t.state, t.t) = (GOING, 1.);
        }
        self.sim.dirty = true;
        self.rebuild();
    }
}
