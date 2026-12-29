//! What passes for a crate. Nobody has to be caught by it: it breathes, it stands straighter than anything carried down by
//! hand, it jumps at a loud noise, and it only ever moves behind somebody's back, where it can be heard. Hurt, it goes for
//! whatever is made of what it goes about in, and patches itself with that (`beings`, by `mends`).

use gem_matter::same::Same;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::changes::mimic::*;

impl World {
    /// Whether the player could see it move: it is in front of them, and in sight.
    fn mimic_watched(&self, m: &Mob, dir: f32) -> bool { angle_gap(dir + std::f32::consts::PI, self.player.face) < WATCHED && clear(&self.floor, m.x, m.y, self.player.x, self.player.y, false) || !self.party.alone() && self.anybody(|p| angle_gap((m.y - p.y).arctangent2(m.x - p.x), p.face) < WATCHED && clear(&self.floor, m.x, m.y, p.x, p.y, false)) }

    pub(super) fn mimic_acts(&mut self, m: &mut Mob, d: f32, dir: f32) -> Option<bool> {
        if m.mode != Mode::Sleep { return None; }
        let watched = self.mimic_watched(m, dir);
        // Near enough: it has waited for this.
        if d < SPRINGS && self.sees_player(m, false) {
            m.wits.turn.known = true;
            m.face = dir;
            m.set(Mode::Rise);
            self.being_says(m, crate::beings::WAKES);
            return Some(true);
        }
        // Behind their back it comes a little nearer, with a knock for every step. It does not follow anybody far.
        let home = (m.x - m.tx).hypotenuse(m.y - m.ty) < STRAYS;
        // Once it has given itself away there is no more use in that.
        if !watched && !m.wits.turn.known && home && d < STALKS && self.sees_player(m, false) {
            let to = (self.player.x, self.player.y);
            let (face, x, y) = (m.face, m.x, m.y);
            if crate::mobs::open_line(&self.floor, m.feet_at(), to, 0.3, &self.sim.walk) { self.go(m, to, SHUFFLES, 0.36); }
            m.face = face;
            m.v += (m.x - x).hypotenuse(m.y - y);
            if m.v > STEP { m.v = 0.; self.being_says(m, crate::beings::TREADS); }
        }
        // Down again somewhere else, that is where it is at home.
        if m.t < DT * 1.5 { (m.tx, m.ty) = (m.x, m.y); }
        Some(true)
    }
    /// Shut, it does not get up for a noise; but a loud one makes it jump, and no crate does that.
    pub(super) fn mimic_hears(&mut self, m: &mut Mob, n: &crate::sim::Noise, d: f32) -> bool {
        if m.mode != Mode::Sleep { return false; }
        if n.r >= JUMPS_AT && d < n.r * 0.5 && self.time >= m.timer { m.timer = self.time + 1.5; m.wits.turn.known = true; self.being_says(m, crate::beings::OWN); }
        true
    }
    /// Whoever finds it out has what it had swallowed.
    pub(super) fn mimic_falls(&mut self, m: &Mob) {
        let (room, depth) = (self.floor.room_of(m.x, m.y).max(0) as usize, self.depth);
        let item = crate::data::roll_item(self.rng(), depth);
        self.floor.add_thing(crate::map::ThingKind::Drop, m.x, m.y, room).n = item as i32;
    }
}
