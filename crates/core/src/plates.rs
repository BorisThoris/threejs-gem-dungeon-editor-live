//! The plates of the rooms where something is to be counted or remembered feel what lies on them as they feel feet. What comes
//! to lie there, and weighs as much as holds a trap down, is one tread; it says nothing by staying, or by being taken away.
//! Feet do what they always did, whatever lies there, so nothing that lies there can put an answer out of reach.

use crate::state::World;

/// How a plate was when it was last asked, in its `state`. A plate begins as one that nobody has asked.
const FREE: u8 = 1;
const HELD: u8 = 2;

impl World {
    pub(crate) fn plate_feels(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.gone { return; }
        let (was, now) = (t.state, if self.lies_heavy(t.x, t.y) { HELD } else { FREE });
        if was == now { return; }
        self.floor.things[i].state = now;
        // What lay there before anybody came has not trodden on it, and neither has what is set down between one's own feet.
        if was == FREE && self.sim.plate_under != Some(i) { self.tread(i); }
    }
}
