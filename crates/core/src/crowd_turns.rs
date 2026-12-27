//! Contacts made by the motion of the parts, even when neither creature takes a step.

use super::{Meeting, Standing, Step, Volume};
use crate::state::{Mob, Mode, World};
use crate::tuning::crowd::{SEAM, TURN_NEAR, TURN_PROBES, TURN_REFINE, TURN_STEP};
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Part, V, plan};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct CrowdBefore {
    bodies: Vec<(u32, Figure, Standing)>,
    resolved: BTreeSet<(u32, u32)>,
}

impl CrowdBefore {
    pub(super) fn remember_resolution(&mut self, a: u32, b: u32) {
        if !self.bodies.is_empty() { self.resolved.insert((a.smaller(b), a.larger(b))); }
    }

    fn body(&self, m: &Mob) -> Option<&Standing> {
        let i = self.bodies.binary_search_by_key(&m.id, |(id, _, _)| *id).ok()?;
        let (_, f, body) = &self.bodies[i];
        (*f == m.figure()).then_some(body)
    }
}

fn takes_room(m: &Mob) -> bool { m.fightable() && m.mode != Mode::Away && m.flung == (0., 0.) }

fn turn_reach(m: &Mob) -> f32 {
    let (wide, tall) = plan(m.figure()).size;
    wide.larger(tall) * 0.5 + TURN_NEAR
}

fn nearby(a: &Mob, b: &Mob, reach: f32) -> bool {
    let (x, y) = (b.x - a.x, b.y - a.y);
    a.id != b.id && x * x + y * y < reach * reach
}

impl World {
    /// Keep the fitted shapes of those close enough to meet over the next step.
    pub(crate) fn crowd_before(&mut self, mobs: &[Mob]) -> CrowdBefore {
        let mut before = CrowdBefore::default();
        let people: Vec<_> = mobs.iter().filter(|m| takes_room(m)).map(|m| (m, turn_reach(m))).collect();
        if people.len() < 2 { return before; }
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        for &(m, reach) in &people {
            if !people.iter().any(|&(b, r)| nearby(m, b, reach + r)) { continue; }
            before.bodies.push((m.id, m.figure(), Standing::of(self, m, &mut pose, &mut spare)));
        }
        (self.sim.pose, self.sim.spare) = (pose, spare);
        before.bodies.sort_by_key(|(id, _, _)| *id);
        before
    }

    pub(crate) fn crowd_turns(&mut self, mobs: &mut [Mob], before: &CrowdBefore) {
        if before.bodies.len() < 2 { return; }
        let mut people: Vec<_> = mobs.iter().enumerate().filter(|(_, m)| takes_room(m))
            .filter_map(|(i, m)| before.body(m).map(|p| (p, turn_reach(m), Step::of(i, m)))).collect();
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        for i in 0..people.len() {
            let (left, right) = people.split_at_mut(i + 1);
            let (was, ar, a) = &mut left[i];
            for (other_was, br, b) in right {
                let (left, right) = mobs.split_at_mut(b.k);
                let (one, other) = (&mut left[a.k], &mut right[0]);
                if before.resolved.contains(&(one.id.smaller(other.id), one.id.larger(other.id))) { continue; }
                if !nearby(one, other, *ar + *br + (a.by - b.by).len()) { continue; }
                let (left_radius, right_radius) = (a.radius, b.radius);
                let sa = a.body.get_or_insert_with(|| Standing::of(self, one, &mut pose, &mut spare));
                let sb = b.body.get_or_insert_with(|| Standing::of(self, other, &mut pose, &mut spare));
                let a = Sweep::new(was, sa, one);
                let b = Sweep::new(other_was, sb, other);
                let levels = self.floor.tall && (one.z - other.z).abs() > SEAM;
                let Some((met, closing)) = a.meets(&b, levels) else { continue };
                self.crowd_pair(one, other, left_radius, right_radius, closing, met);
            }
        }
        (self.sim.pose, self.sim.spare) = (pose, spare);
        for (_, _, b) in people {
            let m = &mut mobs[b.k];
            if V(m.x - m.px, m.y - m.py, 0.) == b.by { continue; }
            self.stops_at_the_shop(m);
            m.room = self.floor.room_of(m.x, m.y);
        }
    }
}

struct Sweep<'a> { before: &'a Standing, now: &'a Standing, shift: V, by: V }

impl<'a> Sweep<'a> {
    fn new(before: &'a Standing, now: &'a Standing, m: &Mob) -> Self {
        let shift = V(m.x - now.center.0, m.y - now.center.1, 0.);
        let by = now.center + shift - before.center;
        Self { before, now, shift, by }
    }

    fn parts(&self) -> impl Iterator<Item = PartSweep<'a>> + '_ {
        self.before.parts.iter().zip(&self.now.parts).filter_map(|(a, b)| Some(PartSweep::new(a.as_ref()?, b.as_ref()?, self.shift, self.by)))
    }

    fn meets(&self, b: &Self, levels: bool) -> Option<(Meeting, f32)> {
        let parts: Vec<_> = b.parts().collect();
        let root_motion = self.by - b.by;
        self.parts().flat_map(|x| parts.iter().filter_map(move |&y| x.meets(y, root_motion, levels)))
            .min_by(|(a, _), (b, _)| a.time.against(&b.time).then_with(|| b.deep.against(&a.deep)))
    }
}

#[derive(Clone, Copy)]
struct PartSweep<'a> { before: &'a Volume, now: &'a Volume, shift: V, by: V, changes: f32, reach: f32 }

impl<'a> PartSweep<'a> {
    fn new(before: &'a Volume, now: &'a Volume, shift: V, root_by: V) -> Self {
        let by = now.part.at + shift - before.part.at;
        let sizes = before.edges.into_iter().zip(now.edges);
        let stretch: f32 = sizes.clone().map(|(a, b)| a.len().larger(b.len())).sum();
        let turn: f32 = sizes.map(|(a, b)| (b - a).len()).sum();
        let arm = (before.at - before.part.at).len().larger((now.at - now.part.at).len());
        let turns = [before.part.turn.0, before.part.turn.1, before.part.turn.2].into_iter()
            .zip([now.part.turn.0, now.part.turn.1, now.part.turn.2])
            .map(|(a, b)| (a - b).len()).fold(0., Alike::larger);
        let changes = (by - root_by).len() + turn + (now.local - before.local).len() + arm * turns;
        Self { before, now, shift, by, changes, reach: stretch + arm }
    }

    fn at(self, t: f32) -> Volume {
        let part = Part {
            at: self.before.part.at.lerp(self.now.part.at + self.shift, t),
            turn: self.before.part.turn.blend(self.now.part.turn, t),
        };
        Volume::new(part, self.before.local.lerp(self.now.local, t), self.before.half.lerp(self.now.half, t))
    }

    fn meets(self, b: Self, root_motion: V, levels: bool) -> Option<(Meeting, f32)> {
        let changes = self.changes + b.changes;
        if changes <= SEAM { return None; }
        let gap = b.before.part.at - self.before.part.at;
        let by = self.by - b.by;
        let next = gap - by * (gap.dot(by) / by.dot(by).larger(SEAM * SEAM)).clamp(0., 1.);
        let reach = self.reach + b.reach;
        if next.dot(next) > reach * reach { return None; }

        let here = |a: &Volume, b: &Volume| a.meets(b, V::default(), V::default(), V::default(), gap, levels);
        if here(self.before, b.before).is_some() { return None; }
        let probes = (((changes + by.len()) / TURN_STEP) as usize + 1).clamp(2, TURN_PROBES);
        let step = 1. / probes as f32;
        let mut low = 0.;
        for i in 1..=probes {
            let t = step * i as f32;
            let (a_now, b_now) = (self.at(t), b.at(t));
            let Some(mut found) = here(&a_now, &b_now) else { low = t; continue };
            let mut high = t;
            let mut at = (a_now, b_now);
            let deep = found.deep;
            for _ in 0..TURN_REFINE {
                let middle = (low + high) * 0.5;
                let (a, b) = (self.at(middle), b.at(middle));
                if let Some(m) = here(&a, &b) { high = middle; found = m; at = (a, b); } else { low = middle; }
            }
            let (a, other) = at;
            let a_local = nearest(&a, nearest(&other, a.at).0);
            let b_local = nearest(&other, a_local.0);
            let (from, to) = ((high - step * 0.25).larger(0.), (high + step * 0.25).smaller(1.));
            let shift = |p: Self, where_: V| p.at(to).part.put(where_) - p.at(from).part.put(where_);
            let closing = (shift(self, a_local.1) - shift(b, b_local.1)).dot(found.n) / (to - from);
            if closing <= SEAM || closing - root_motion.dot(found.n) <= SEAM { return None; }
            found.at = (a_local.0 + b_local.0) * 0.5;
            found.time = high;
            found.deep = deep.larger(found.deep);
            return Some((found, closing));
        }
        None
    }
}

/// A point on a part and its coordinates on the body, used to measure motion at contact.
fn nearest(p: &Volume, at: V) -> (V, V) {
    let d = at - p.at;
    let along = |a: V, half: f32| (d.dot(a) / a.dot(a).larger(SEAM * SEAM)).clamp(-half, half);
    let r = p.part.turn;
    let local = p.local + V(along(r.0, p.half.0), along(r.1, p.half.1), along(r.2, p.half.2));
    (p.part.put(local), local)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm(angle: f32) -> Volume {
        Volume::new(Part { at: V::default(), turn: gem_matter::yaw(angle) }, V(0.4, 0., 0.), V(0.4, 0.017, 0.04))
    }

    fn peer(z: f32) -> Volume {
        Volume::new(Part { at: V(0.68, 0.12, z), turn: gem_matter::R::ID }, V::default(), V(0.045, 0.045, 0.045))
    }

    #[test]
    fn a_turning_arm_hits_between_clear_poses() {
        let (before, now, peer) = (arm(-0.5), arm(0.5), peer(0.));
        let still = V::default();
        assert!(before.meets(&peer, still, still, still, peer.at, false).is_none());
        assert!(now.meets(&peer, still, still, still, peer.at, false).is_none());
        let (met, closing) = PartSweep::new(&before, &now, still, still).meets(PartSweep::new(&peer, &peer, still, still), still, false).unwrap();
        assert!(met.time > 0. && met.time < 1. && met.n.1 > 0. && closing > 0.);
    }

    #[test]
    fn a_turning_arm_clears_a_peer_above_it() {
        let (before, now, peer) = (arm(-0.5), arm(0.5), peer(0.16));
        let still = V::default();
        assert!(PartSweep::new(&before, &now, still, still).meets(PartSweep::new(&peer, &peer, still, still), still, false).is_none());
    }

    #[test]
    fn an_arm_retreating_from_a_peer_is_left_to_the_root_sweep() {
        let (before, now, peer) = (arm(-0.4), arm(-0.5), peer(0.));
        let (still, walking) = (V::default(), V(0., 0.6, 0.));
        assert!(now.meets(&peer, walking, still, still, peer.at, false).is_none());
        let a = PartSweep::new(&before, &now, walking, walking);
        let b = PartSweep::new(&peer, &peer, still, still);
        assert!(a.meets(b, still, false).is_some());
        assert!(a.meets(b, walking, false).is_none());
    }
}
