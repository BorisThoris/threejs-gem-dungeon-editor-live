//! Where the Harrier can carry its body. The room still fits the wings and the strike individually.

use crate::state::{Mob, World};
use crate::tuning::{HARRIER_CORE, HARRIER_REACH, wall_pose::GAP};
use crate::wall_pose::Room;
use gem_matter::V;
use gem_matter::same::{Alike, Same};

impl World {
    /// Away creatures enter from a clear point on the edge of the fight.
    pub(super) fn harrier_entrance(&self, x: f32, y: f32, angle: f32) -> Option<(V, f32)> {
        let f = &self.floor;
        let (r, lift) = HARRIER_CORE;
        for i in 0..8 {
            let a = angle + i as f32 * std::f32::consts::FRAC_PI_4;
            let (x, y) = f.within(x + a.cosine() * HARRIER_REACH, y + a.sine() * HARRIER_REACH);
            if !f.is_land() && !f.tile(x, y).open() { continue; }
            let ground = f.ground_at(x, y);
            let mut h = 4.;
            if !f.is_land() { h = h.smaller(f.roof_over(x, y, ground) - ground - lift - r - GAP); }
            let p = V(x, y, ground + h + lift);
            if h > 0. && !Room::around_world(self, p, r).shut_with_floor(p, r) { return Some((V(x, y, ground), h)); }
        }
        None
    }

    /// The torso follows the permitted part of the step and can keep going along a surface.
    pub(super) fn harrier_flight(&self, m: &mut Mob, want: V) -> Option<V> {
        let f = &self.floor;
        let (r, lift) = HARRIER_CORE;
        let base = if f.tall { m.z } else { f.ground_at(m.x, m.y) };
        let (x, y) = f.within(want.0, want.1);
        let mut from = V(m.x, m.y, base + m.h + lift);
        let to = V(x, y, base + want.2 + lift);
        let room = Room::around_world(self, from.lerp(to, 0.5), 1. + r + (to - from).len() * 0.5);
        // Old saves can begin over the ceiling. Get below it at the same place before attempting to move.
        if !f.is_land() && f.tile(m.x, m.y).open() {
            from.2 = from.2.smaller(f.ceil_at(m.x, m.y) - r - GAP);
        }
        for _ in 0..3 {
            let Some(by) = room.free_from_floor(from, r) else { break };
            from = from + by + by.norm() * GAP;
        }
        if room.shut_with_floor(from, r) { return Some((from - to).norm()); }
        let (at, met) = if let Some((at, n)) = room.sweep_with_floor(from, to, r) {
            let by = to - at;
            let along = at + by - n * by.dot(n).smaller(0.);
            let slid = room.sweep_with_floor(at, along, r).map_or(along, |(p, _)| p);
            (slid, Some(n))
        } else { (to, None) };
        let feet = at.2 - lift;
        let base = f.bears(at.0, at.1, feet);
        (m.x, m.y, m.z, m.h) = (at.0, at.1, base, (feet - base).larger(0.));
        met
    }
}
