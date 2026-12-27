//! Draw late current movement after the motions against which it was solved.

use crate::map::Floor;
use crate::places::Which;
use crate::state::{Mob, Mode, Phase, World};
use gem_matter::{Act, Figure, Part, V};
use std::collections::BTreeMap;

const CURRENT_START: f32 = 0.5;

/// One root and pose clock for the model, shield and the effects around them.
#[derive(Clone, Copy)]
pub struct DrawnMob<'a> {
    pub at: V,
    pub(crate) ahead: f32,
    pub(crate) rig_shift: V,
    current: Option<(&'a Leg, f32)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Shape {
    at: V, figure: Figure, mode: Mode, action: (Act, f32), face: f32, high: f32,
    body: u32, shield: Option<(u32, f32)>,
}

impl Shape {
    fn of(w: &World, m: &Mob) -> Self {
        Self {
            at: m.pose_root(&w.floor, 1.), figure: m.figure(), mode: m.mode, action: m.act(), face: m.face, high: m.h,
            body: m.body.rev, shield: m.shield.as_ref().map(|h| (h.body.rev, h.up)),
        }
    }
}

#[derive(Clone)]
struct Pose { shape: Shape, body: Vec<Part>, shield: Vec<Part> }

impl Pose {
    fn of(w: &World, m: &Mob) -> Self {
        let shape = Shape::of(w, m);
        let mut body = Vec::new();
        m.stand_in(w, 1., &mut body, &mut Default::default());
        let mut shield = Vec::new();
        if m.shield.is_some() {
            shield.clone_from(&body);
            m.fit_shield(w, 1., &mut shield);
        }
        Self { shape, body, shield }
    }
}

#[derive(Clone)]
struct Leg { slot: u32, from: Pose, to: Pose }

impl DrawnMob<'_> {
    pub(crate) fn current_parts(self, shield: bool, out: &mut Vec<Part>) -> bool {
        let Some((leg, t)) = self.current else { return false; };
        let (from, to) = if shield { (&leg.from.shield, &leg.to.shield) } else { (&leg.from.body, &leg.to.body) };
        if t <= 0. { out.clone_from(from); return true; }
        if t >= 1. { out.clone_from(to); return true; }
        let (a, b) = (V(0., 0., leg.from.shape.at.2), V(0., 0., leg.to.shape.at.2));
        let rise = V(0., 0., self.at.2);
        out.clear();
        // Keep the same blended parts that the swept fit checked, including the shield on its grip.
        out.extend(from.iter().zip(to).map(|(from, to)| Part {
            at: (from.at + a).lerp(to.at + b, t) - rise,
            turn: from.turn.blend(to.turn, t),
        }));
        true
    }
}

#[derive(Clone, Default)]
pub(crate) struct MobMotion {
    recording: bool,
    step: Option<(Which, f32)>,
    scenery: [u32; 3],
    slots: u32,
    tracks: BTreeMap<u32, Vec<Leg>>,
}

impl MobMotion {
    pub(crate) fn clear(&mut self) { *self = Self::default(); }
    pub(crate) fn begin(&mut self) { self.recording = true; }
    pub(crate) fn ends(&mut self, place: Which, time: f32) {
        self.recording = false;
        if self.slots > 0 { self.step = Some((place, time)); }
    }
}

impl Mob {
    pub(crate) fn pose_root(&self, floor: &Floor, ahead: f32) -> V {
        let (x, y) = (self.px + (self.x - self.px) * ahead, self.py + (self.y - self.py) * ahead);
        let z = if floor.tall { self.pz + (self.z - self.pz) * ahead } else { floor.ground_at(x, y) };
        V(x, y, z)
    }
}

impl World {
    /// Record only accepted transactions. Both participants have the same interval.
    pub(crate) fn notes_current_move(&mut self, before: &Mob, after: &Mob, peer: Option<(&Mob, &Mob)>) {
        if !self.sim.mob_motion.recording { return; }
        let slot = self.sim.mob_motion.slots;
        let leg = |a, b| Leg { slot, from: Pose::of(self, a), to: Pose::of(self, b) };
        let driver = leg(before, after);
        let peer = peer.map(|(a, b)| (a.id, leg(a, b)));
        let scenery = self.current_scenery();
        let motion = &mut self.sim.mob_motion;
        if slot == 0 { motion.scenery = scenery; }
        motion.slots += 1;
        motion.tracks.entry(before.id).or_default().push(driver);
        if let Some((id, leg)) = peer { motion.tracks.entry(id).or_default().push(leg); }
    }

    fn current_scenery(&self) -> [u32; 3] { [self.sim.rev, self.building.rev, self.building.leaf_rev] }

    fn current_motion_is_latest(&self) -> bool {
        self.phase == Phase::Play && self.sim.mob_motion.step == Some((self.floor.which(), self.time))
    }

    fn has_current_motion(&self) -> bool {
        self.current_motion_is_latest() && self.sim.mob_motion.scenery == self.current_scenery()
    }

    /// The rest of the tick finishes before the late current traverses its accepted paths.
    pub fn before_current_alpha(&self, alpha: f32) -> f32 {
        if self.has_current_motion() { (alpha / CURRENT_START).clamp(0., 1.) } else { alpha }
    }

    /// The root and pose of a creature in the displayed frame.
    pub fn drawn_mob_at<'a>(&'a self, m: &Mob, alpha: f32) -> DrawnMob<'a> {
        let ahead = self.before_current_alpha(alpha);
        let motion = &self.sim.mob_motion;
        let track = self.current_motion_is_latest().then(|| motion.tracks.get(&m.id)).flatten();
        let fallback = |ahead| DrawnMob { at: m.pose_root(&self.floor, ahead), ahead, rig_shift: V::default(), current: None };
        let Some(legs) = track else { return fallback(ahead); };
        let (first, last) = (&legs[0], &legs[legs.len() - 1]);
        if !self.has_current_motion() || last.to.shape != Shape::of(self, m) { return fallback(1.); }
        if alpha < CURRENT_START {
            let from = first.from.shape.at;
            let at = V(m.px + (from.0 - m.px) * ahead, m.py + (from.1 - m.py) * ahead, m.pz + (from.2 - m.pz) * ahead);
            let at = if self.floor.tall { at } else { V(at.0, at.1, self.floor.ground_at(at.0, at.1)) };
            let rig_shift = V(from.0 - m.x, from.1 - m.y, 0.);
            return DrawnMob { at, ahead, rig_shift, current: None };
        }
        let clock = ((alpha - CURRENT_START) / (1. - CURRENT_START)).clamp(0., 1.) * motion.slots as f32;
        let k = legs.partition_point(|leg| leg.slot as f32 <= clock);
        let leg = &legs[k.saturating_sub(1)];
        let t = (clock - leg.slot as f32).clamp(0., 1.);
        let at = if t <= 0. { leg.from.shape.at } else if t >= 1. { leg.to.shape.at } else { leg.from.shape.at.lerp(leg.to.shape.at, t) };
        DrawnMob { at, ahead: 1., rig_shift: V::default(), current: Some((leg, t)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;

    #[test]
    fn both_bodies_play_a_current_push_on_the_same_clock() {
        let mut w = World::lab(5);
        w.mobs.clear();
        for x in [6., 8., 10.] { w.lab_beast(MobKind::Rat, x, 7.); }
        let from = w.mobs.clone();
        w.mobs[0].x += 0.4;
        w.mobs[1].x += 0.2;
        w.mobs[2].y += 0.6;
        let to = w.mobs.clone();
        w.sim.mob_motion.begin();
        w.notes_current_move(&from[0], &to[0], Some((&from[1], &to[1])));
        w.notes_current_move(&from[2], &to[2], None);
        w.sim.mob_motion.ends(w.floor.which(), w.time);
        for (i, mid) in [(0, 6.2), (1, 8.1)] {
            assert!((w.drawn_mob_at(&to[i], 0.625).at.0 - mid).abs() < 1e-5);
            assert_eq!(w.drawn_mob_at(&to[i], 0.875).at.0, to[i].x);
        }
        assert_eq!(w.drawn_mob_at(&to[2], 0.625).at.1, from[2].y);
        assert!((w.drawn_mob_at(&to[2], 0.875).at.1 - 7.3).abs() < 1e-5);

        w.building.leaf_rev += 1;
        assert_eq!(w.before_current_alpha(0.5), 0.5);
        assert_eq!(w.drawn_mob_at(&to[0], 0.).at.0, to[0].x, "a changed room uses the committed position");
    }
}
