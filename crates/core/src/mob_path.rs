//! Draw creature movement in the order that the room and the other bodies accepted it.

use crate::ether::Body;
use crate::map::{DoorKind, Floor, ThingKind};
use crate::places::Which;
use crate::state::{Mob, Mode, Phase, World};
use gem_matter::{Act, Figure, Part, R, V};
use std::collections::BTreeMap;

const CURRENT_START: f32 = 0.5;
const FLIGHT_START: f32 = 0.25;
const FLIGHT_END: f32 = 0.75;

/// One root and pose clock for the model, shield and the effects around them.
#[derive(Clone, Copy)]
pub struct DrawnMob<'a> {
    pub at: V,
    pub(crate) ahead: f32,
    pub(crate) rig_shift: V,
    fitted: Option<(&'a Leg, f32)>,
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
struct Leg { start: f32, end: f32, from: Pose, to: Pose }

impl Leg {
    fn sample(&self, t: f32) -> DrawnMob<'_> {
        let at = if t <= 0. { self.from.shape.at } else if t >= 1. { self.to.shape.at } else { self.from.shape.at.lerp(self.to.shape.at, t) };
        DrawnMob { at, ahead: 1., rig_shift: V::default(), fitted: Some((self, t)) }
    }
}

fn sample(legs: &[Leg], clock: f32) -> DrawnMob<'_> {
    let i = legs.partition_point(|leg| leg.start <= clock);
    let leg = &legs[i.saturating_sub(1)];
    let t = if clock < leg.start { 0. } else if clock >= leg.end { 1. } else { (clock - leg.start) / (leg.end - leg.start) };
    leg.sample(t)
}

impl DrawnMob<'_> {
    pub(crate) fn fitted_parts(self, shield: bool, out: &mut Vec<Part>) -> bool {
        let Some((leg, t)) = self.fitted else { return false; };
        let (from, to) = if shield { (&leg.from.shield, &leg.to.shield) } else { (&leg.from.body, &leg.to.body) };
        if t <= 0. { out.clone_from(from); return true; }
        if t >= 1. { out.clone_from(to); return true; }
        let (a, b) = (V(0., 0., leg.from.shape.at.2), V(0., 0., leg.to.shape.at.2));
        let rise = V(0., 0., self.at.2);
        out.clear();
        // Keep the same blended parts that the swept fit checked, including the shield on its grip.
        out.extend(from.iter().zip(to).map(|(from, to)| Part {
            at: (from.at + a).lerp(to.at + b, t) - rise,
            turn: if from.turn == to.turn { from.turn } else { from.turn.blend(to.turn, t) },
        }));
        true
    }
}

#[derive(Clone, Default)]
struct Missing { rev: Option<u32>, slots: Vec<u64> }

impl Missing {
    fn notes(&mut self, body: &Body) {
        if self.rev == Some(body.rev) { return; }
        self.rev = Some(body.rev);
        if self.slots.len() < body.skin.len().div_ceil(64) { self.slots.resize(body.skin.len().div_ceil(64), 0); }
        for (i, skin) in body.skin.iter().enumerate() {
            if !skin.held { self.slots[i / 64] |= 1 << (i % 64); }
        }
    }

    fn contained(&self, body: &Body) -> bool {
        self.slots.iter().enumerate().all(|(block, &bits)| {
            let mut bits = bits;
            while bits != 0 {
                let i = block * 64 + bits.trailing_zeros() as usize;
                if body.skin.get(i).is_none_or(|s| s.held) { return false; }
                bits &= bits - 1;
            }
            true
        })
    }
}

#[derive(Clone)]
struct ForcedTrack {
    legs: Vec<Leg>, figure: Figure, same_figure: bool, body: Missing, shield: Missing, always_shield: bool,
    end: Option<ForcedSeal>,
}

impl ForcedTrack {
    fn new(m: &Mob) -> Self {
        Self { legs: vec![], figure: m.figure(), same_figure: true, body: Missing::default(), shield: Missing::default(), always_shield: true, end: None }
    }

    fn notes(&mut self, m: &Mob) {
        self.same_figure &= m.figure() == self.figure;
        self.body.notes(&m.body);
        if let Some(h) = &m.shield { self.shield.notes(&h.body); } else { self.always_shield = false; }
    }

    fn fits(&self, m: &Mob) -> bool {
        // The picture uses the remaining grains. A lost grain leaves a hole, and a new one needs a new fit.
        self.same_figure && m.figure() == self.figure && self.body.contained(&m.body)
            && m.shield.as_ref().is_none_or(|h| self.always_shield && self.shield.contained(&h.body))
    }
}

#[derive(Clone)]
struct ForcedSeal { shape: Shape, bones: Option<Vec<(V, R, f32, V)>> }

impl ForcedSeal {
    fn of(w: &World, m: &Mob) -> Self {
        Self { shape: Shape::of(w, m), bones: m.limp.as_ref().map(|l| l.limbs.iter().map(|b| (b.at, b.turn, b.mass, b.lead)).collect()) }
    }

    fn matches(&self, w: &World, m: &Mob) -> bool {
        self.shape == Shape::of(w, m) && match (&self.bones, &m.limp) {
            (None, None) => true,
            (Some(was), Some(l)) => was.iter().copied().eq(l.limbs.iter().map(|b| (b.at, b.turn, b.mass, b.lead))),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct LeafFit { kind: DoorKind, xy: (i32, i32), wide: i32, across: bool, open: f32, broken: bool, barred: bool, grate: bool, ground: f32 }

#[derive(Clone, Copy, PartialEq)]
struct PropFit { id: usize, kind: ThingKind, xy: (f32, f32), face: f32, n: i32, v: u8, stance: (bool, u8, f32), ground: f32, sunk: f32, rev: u32 }

#[derive(Clone)]
struct ForcedRoom { rev: [u32; 5], leaves: Vec<LeafFit>, props: Vec<PropFit> }

impl ForcedRoom {
    fn leaves(w: &World) -> impl Iterator<Item = LeafFit> + '_ {
        w.floor.doors.iter().map(|d| {
            let (x, y) = d.center();
            LeafFit { kind: d.kind, xy: (d.x, d.y), wide: d.wide, across: d.across, open: d.open, broken: d.broken, barred: d.barred,
                grate: d.grate_until > w.time, ground: w.floor.ground_at(x, y) }
        })
    }

    fn props(w: &World) -> impl Iterator<Item = PropFit> + '_ {
        w.floor.things.iter().enumerate().filter(|(_, t)| t.solid && !t.gone).map(|(id, t)| {
            let prop = w.props.iter().find(|p| p.thing == id);
            PropFit { id, kind: t.kind, xy: (t.x, t.y), face: t.face, n: t.n, v: t.v, stance: (t.on, t.state, t.t), ground: w.floor.foot_of(t),
                sunk: prop.map_or(0., |p| p.sunk), rev: prop.map_or(0, |p| p.body.rev) }
        })
    }

    fn revision(w: &World) -> [u32; 5] { [w.sim.rev, w.building.rev, w.building.leaf_rev, w.floor.walls.rev, w.floor.walls.wears] }

    fn of(w: &World) -> Self { Self { rev: Self::revision(w), leaves: Self::leaves(w).collect(), props: Self::props(w).collect() } }

    fn same(&self, w: &World) -> bool {
        self.rev == Self::revision(w) && self.leaves.iter().copied().eq(Self::leaves(w)) && self.props.iter().copied().eq(Self::props(w))
    }
}

#[derive(Clone, Default)]
pub(crate) struct MobMotion {
    recording: bool,
    step: Option<(Which, f32)>,
    scenery: [u32; 3],
    slots: u32,
    tracks: BTreeMap<u32, Vec<Leg>>,
    forced_room: Option<ForcedRoom>,
    forced: BTreeMap<u32, ForcedTrack>,
    forced_valid: bool,
    flight_seen: bool,
    recoil_slots: u32,
    vertical_slots: u32,
    forced_room_started: bool,
}

impl MobMotion {
    pub(crate) fn clear(&mut self) { *self = Self::default(); }
    pub(crate) fn begin(&mut self) { self.recording = true; }
    pub(crate) fn ends(&mut self, place: Which, time: f32) {
        self.recording = false;
        if self.slots > 0 || !self.forced.is_empty() { self.step = Some((place, time)); }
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
        let leg = |a, b| Leg { start: slot as f32, end: (slot + 1) as f32, from: Pose::of(self, a), to: Pose::of(self, b) };
        let driver = leg(before, after);
        let peer = peer.map(|(a, b)| (a.id, leg(a, b)));
        let scenery = self.current_scenery();
        let motion = &mut self.sim.mob_motion;
        if slot == 0 { motion.scenery = scenery; }
        motion.slots += 1;
        motion.tracks.entry(before.id).or_default().push(driver);
        if let Some((id, leg)) = peer { motion.tracks.entry(id).or_default().push(leg); }
    }

    pub(crate) fn starts_flight_draw(&mut self) { self.starts_forced_room(); }

    fn starts_forced_room(&mut self) {
        if self.sim.mob_motion.recording && !self.sim.mob_motion.forced_room_started {
            self.sim.mob_motion.forced_room = Some(ForcedRoom::of(self));
            self.sim.mob_motion.forced_room_started = true;
        }
    }

    pub(crate) fn holds_flight_pose(&mut self, m: &Mob, at: f32) {
        if !self.sim.mob_motion.recording || self.sim.mob_motion.forced.contains_key(&m.id) { return; }
        self.notes_flight_move(m, m, at, at);
    }

    pub(crate) fn notes_flight_move(&mut self, before: &Mob, after: &Mob, start: f32, end: f32) {
        if !self.sim.mob_motion.recording { return; }
        self.sim.mob_motion.flight_seen = true;
        self.notes_forced_move(before, after, start, end);
    }

    pub(crate) fn notes_recoil_push(&mut self, mobs: &[Mob], k: usize, after: &Mob, peer: Option<(&Mob, &Mob)>, reach: f32) -> Option<f32> {
        if !self.sim.mob_motion.recording { return None; }
        self.starts_forced_room();
        self.forced_room_changed();
        let slot = self.sim.mob_motion.recoil_slots;
        let (start, end) = (1. + slot as f32, 2. + slot as f32);
        let driver = &mobs[k];
        for m in mobs.iter().filter(|m| m.id == driver.id || m.fightable() && m.mode != Mode::Away && crate::current_motion::close(driver, m, reach)) {
            if self.sim.mob_motion.forced.get(&m.id).is_none_or(|t| t.legs.last().is_none_or(|l| l.start < 1.)) {
                self.notes_forced_move(m, m, 1., 1.);
            }
        }
        self.notes_forced_move(driver, after, start, end);
        if let Some((before, after)) = peer { self.notes_forced_move(before, after, start, end); }
        self.sim.mob_motion.recoil_slots += 1;
        Some(end)
    }

    pub(crate) fn notes_recoil_change(&mut self, m: &Mob, at: f32) { self.notes_forced_move(m, m, at, at); }

    pub(crate) fn records_vertical(&self) -> bool { self.sim.mob_motion.recording }

    /// The room and fitted parts agree on each accepted rise or descent.
    pub(crate) fn notes_vertical_move(&mut self, before: &Mob, after: &Mob) {
        self.starts_forced_room();
        self.forced_room_changed();
        let clock = &mut self.sim.mob_motion;
        let start = 1. + (clock.recoil_slots + clock.vertical_slots) as f32;
        clock.vertical_slots += 1;
        self.notes_forced_move(before, after, start, start + 1.);
    }

    fn notes_forced_move(&mut self, before: &Mob, after: &Mob, start: f32, end: f32) {
        let from = Pose::of(self, before);
        let to = if start == end { from.clone() } else { Pose::of(self, after) };
        let track = self.sim.mob_motion.forced.entry(before.id).or_insert_with(|| ForcedTrack::new(before));
        track.notes(before);
        track.notes(after);
        track.legs.push(Leg { start, end, from, to });
    }

    pub(crate) fn forced_room_changed(&mut self) {
        if self.sim.mob_motion.forced_room.as_ref().is_some_and(|room| !room.same(self)) {
            self.sim.mob_motion.forced_room = None;
        }
    }

    pub(crate) fn seals_forced_draw(&mut self) {
        if self.sim.mob_motion.forced.is_empty() { return; }
        self.forced_room_changed();
        let mut tracks = std::mem::take(&mut self.sim.mob_motion.forced);
        if self.sim.mob_motion.forced_room.is_some() {
            for m in &self.mobs {
                if let Some(track) = tracks.get_mut(&m.id) && track.fits(m) { track.end = Some(ForcedSeal::of(self, m)); }
            }
        }
        self.sim.mob_motion.forced_valid = tracks.values().any(|t| t.end.is_some());
        self.sim.mob_motion.forced = tracks;
    }

    fn current_scenery(&self) -> [u32; 3] { [self.sim.rev, self.building.rev, self.building.leaf_rev] }

    fn current_motion_is_latest(&self) -> bool {
        self.phase == Phase::Play && self.sim.mob_motion.step == Some((self.floor.which(), self.time))
    }

    fn has_current_motion(&self) -> bool {
        self.current_motion_is_latest() && self.sim.mob_motion.slots > 0 && self.sim.mob_motion.scenery == self.current_scenery()
    }

    fn has_forced_motion(&self) -> bool {
        self.current_motion_is_latest() && self.sim.mob_motion.forced_valid
            && self.sim.mob_motion.forced_room.as_ref().is_some_and(|r| r.rev == ForcedRoom::revision(self) && r.leaves.iter().copied().eq(ForcedRoom::leaves(self)))
    }

    /// The rest of the tick finishes before the late current traverses its accepted paths.
    pub fn before_current_alpha(&self, alpha: f32) -> f32 {
        if self.has_current_motion() { (alpha / CURRENT_START).clamp(0., 1.) } else { alpha }
    }

    /// Doors and the earlier delver path finish before the forced movements they were solved against.
    pub(crate) fn before_mob_motion_alpha(&self, alpha: f32) -> f32 {
        let before = self.before_current_alpha(alpha);
        if self.has_forced_motion() { (before / FLIGHT_START).clamp(0., 1.) } else { before }
    }

    /// Forced paths are fitted against the committed room, including its grates.
    pub fn draws_solved_flight_room(&self, alpha: f32) -> bool {
        self.has_forced_motion() && self.before_current_alpha(alpha) >= FLIGHT_START
    }

    /// The root and pose of a creature in the displayed frame.
    pub fn drawn_mob_at<'a>(&'a self, m: &Mob, alpha: f32) -> DrawnMob<'a> {
        let previous = self.before_current_alpha(alpha);
        let forced = self.has_forced_motion();
        let ahead = if forced { (previous / FLIGHT_START).clamp(0., 1.) } else { previous };
        let motion = &self.sim.mob_motion;
        let latest = self.current_motion_is_latest();
        let fallback = |ahead| DrawnMob { at: m.pose_root(&self.floor, ahead), ahead, rig_shift: V::default(), fitted: None };
        if !latest { return fallback(ahead); }
        let current = motion.tracks.get(&m.id);
        let current_ok = current.filter(|legs| self.has_current_motion() && legs[legs.len() - 1].to.shape == Shape::of(self, m));
        if alpha >= CURRENT_START && let Some(legs) = current_ok {
            let clock = ((alpha - CURRENT_START) / (1. - CURRENT_START)).clamp(0., 1.) * motion.slots as f32;
            return sample(legs, clock);
        }
        if let Some(track) = motion.forced.get(&m.id) {
            if !forced || !track.end.as_ref().is_some_and(|seal| seal.matches(self, m)) { return fallback(1.); }
            let first = &track.legs[0];
            if previous < FLIGHT_START {
                let from = first.from.shape.at;
                if m.pose_root(&self.floor, 0.) == from { return first.sample(0.); }
                return self.drawn_mob_prefix(m, from, ahead);
            }
            if previous < FLIGHT_END {
                let t = (previous - FLIGHT_START) / (FLIGHT_END - FLIGHT_START);
                let phases = [(0., u32::from(motion.flight_seen)), (1., motion.recoil_slots),
                    (1. + motion.recoil_slots as f32, motion.vertical_slots)];
                let phases = || phases.into_iter().filter(|&(_, slots)| slots > 0);
                let mut phase = t * phases().count() as f32;
                for (start, slots) in phases() {
                    if phase < 1. { return sample(&track.legs, start + phase * slots as f32); }
                    phase -= 1.;
                }
                let clock = 1. + (motion.recoil_slots + motion.vertical_slots) as f32;
                return sample(&track.legs, clock);
            }
            // A pose change after these translations appears at its committed fit.
            return current_ok.map_or_else(|| fallback(1.), |legs| legs[0].sample(0.));
        }
        if let Some(legs) = current_ok {
            return self.drawn_mob_prefix(m, legs[0].from.shape.at, ahead);
        }
        fallback(if current.is_some() { 1. } else { ahead })
    }

    fn drawn_mob_prefix<'a>(&self, m: &Mob, from: V, ahead: f32) -> DrawnMob<'a> {
        let at = V(m.px + (from.0 - m.px) * ahead, m.py + (from.1 - m.py) * ahead, m.pz + (from.2 - m.pz) * ahead);
        let at = if self.floor.tall { at } else { V(at.0, at.1, self.floor.ground_at(at.0, at.1)) };
        let rig_shift = V(from.0 - m.x, from.1 - m.y, 0.);
        DrawnMob { at, ahead, rig_shift, fitted: None }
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
