//! What the Crown Warden stands on. It is the stopper on a gap that was there before there was anything else, and ether that has
//! never been anything comes up out of it. When it lies, the floor under it goes, by the rule of all thin ground, and one looks
//! down. There is no floor below that one: nobody falls, and nothing that goes down it is seen again.

use crate::ground::GOING;
use crate::map::*;
use crate::state::*;
use crate::tuning::{FLOORS, crown::{GAP, GAP_OFF}};

impl World {
    /// Whether this is the floor with nothing under it.
    pub fn over_the_gap(&self) -> bool { self.depth > FLOORS }
    /// Where there is no floor any more, and what has no name yet comes up.
    pub fn gap(&self) -> impl Iterator<Item = (f32, f32)> + '_ { self.floor.things.iter().filter(|t| self.over_the_gap() && !t.gone && crate::ground::open(t)).map(|t| (t.x, t.y)) }
    /// The floor round there cracks, and is about to go: never under whoever looks on.
    pub(crate) fn gap_opens(&mut self, x: f32, y: f32) {
        let (f, p) = (&self.floor, &self.player);
        let r = GAP.ceil() as i32;
        let at: Vec<(f32, f32)> = (-r..=r).flat_map(|b| (-r..=r).map(move |a| (x.floor() + a as f32 + 0.5, y.floor() + b as f32 + 0.5)))
            .filter(|q| (q.0 - x).hypot(q.1 - y) < GAP && (q.0 - p.x).abs().max((q.1 - p.y).abs()) > GAP_OFF && f.tile(q.0, q.1) == Tile::Floor).collect();
        for (x, y) in at {
            let room = self.floor.room_of(x, y).max(0) as usize;
            let t = self.floor.add_thing(ThingKind::Slab, x, y, room);
            (t.state, t.t) = (GOING, 1.);
        }
        self.sim.dirty = true;
        self.rebuild();
    }
}
