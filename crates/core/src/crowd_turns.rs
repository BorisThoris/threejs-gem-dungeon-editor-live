//! Contacts made by the motion of the parts, even when neither creature takes a step.

use super::{Meeting, Standing, Step, Volume};
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, crowd::{SEAM, TURN_NEAR, TURN_PROBES, TURN_REFINE, TURN_STEP}, falls::BEARS_UP};
use crate::wall_pose::Room;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Part, V, plan};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct CrowdBefore {
    bodies: Vec<(u32, Figure, Posed)>,
    resolved: BTreeSet<(u32, u32)>,
}

impl CrowdBefore {
    pub(super) fn remember_resolution(&mut self, a: u32, b: u32) {
        if !self.bodies.is_empty() { self.resolved.insert((a.smaller(b), a.larger(b))); }
    }

    fn body(&self, m: &Mob) -> Option<&Posed> {
        let i = self.bodies.binary_search_by_key(&m.id, |(id, _, _)| *id).ok()?;
        let (_, f, body) = &self.bodies[i];
        (*f == m.figure()).then_some(body)
    }
}

struct Posed { stand: Standing, parts: Vec<Part> }

impl Posed {
    fn of(world: &World, m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Self {
        Self { stand: Standing::of(world, m, pose, spare), parts: pose.clone() }
    }

    fn at(&self, previous: &Self, t: f32, out: &mut Vec<Part>) {
        let rise = V(0., 0., (previous.stand.center.2 - self.stand.center.2) * (1. - t));
        out.clear();
        out.extend(previous.parts.iter().zip(&self.parts).map(|(a, b)| Part {
            at: a.at.lerp(b.at, t) + rise,
            turn: a.turn.blend(b.turn, t),
        }));
    }
}

struct Turning<'a> { before: &'a Posed, now: Option<Posed>, step: Step, near: f32 }

struct TurnHit { met: Meeting, clear: f32, closing: f32, local: [V; 2], pressure: bool }

#[derive(Clone, Copy)]
enum SolveAt { Bones, Roots, Pressure }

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
            before.bodies.push((m.id, m.figure(), Posed::of(self, m, &mut pose, &mut spare)));
        }
        (self.sim.pose, self.sim.spare) = (pose, spare);
        before.bodies.sort_by_key(|(id, _, _)| *id);
        before
    }

    pub(crate) fn crowd_turns(&mut self, mobs: &mut [Mob], before: &CrowdBefore) {
        if before.bodies.len() < 2 { return; }
        let mut people: Vec<_> = mobs.iter().enumerate().filter(|(_, m)| takes_room(m)).filter_map(|(i, m)| {
            Some(Turning { before: before.body(m)?, now: None, step: Step::of(i, m), near: turn_reach(m) })
        }).collect();
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        let mut hits = vec![];
        for i in 0..people.len() {
            let (left, right) = people.split_at_mut(i + 1);
            let a = &mut left[i];
            for (j, b) in right.iter_mut().enumerate() {
                let (one, other) = (&mobs[a.step.k], &mobs[b.step.k]);
                let resolved = before.resolved.contains(&(one.id.smaller(other.id), one.id.larger(other.id)));
                let pressing = one.limp.is_some() && other.limp.is_some();
                if resolved && !pressing { continue; }
                if !nearby(one, other, a.near + b.near + (a.step.by - b.step.by).len()) { continue; }
                let sa = a.now.get_or_insert_with(|| Posed::of(self, one, &mut pose, &mut spare));
                let sb = b.now.get_or_insert_with(|| Posed::of(self, other, &mut pose, &mut spare));
                let a = Sweep { before: &a.before.stand, now: &sa.stand };
                let b = Sweep { before: &b.before.stand, now: &sb.stand };
                let levels = self.floor.tall && (one.z - other.z).abs() > SEAM;
                let solve = if resolved { SolveAt::Pressure } else { SolveAt::Bones };
                if let Some((part, hit)) = a.meets(&b, one, other, levels, solve) && self.crowd_clear(one, other, hit.met.at.2) {
                    hits.push((i, i + 1 + j, part, hit));
                }
            }
        }
        // Once a pose has stopped at a contact, its later unconstrained path is no longer available.
        let ids = |i: usize, j: usize| { let (a, b) = (mobs[people[i].step.k].id, mobs[people[j].step.k].id); (a.smaller(b), a.larger(b)) };
        hits.sort_by(|(a, b, _, x), (c, d, _, y)| x.met.time.against(&y.met.time).then_with(|| ids(*a, *b).cmp(&ids(*c, *d))));
        let mut held = vec![false; people.len()];
        for (i, j, parts, hit) in hits {
            if held[i] || held[j] { continue; }
            let (a, b) = (&people[i], &people[j]);
            let (left, right) = mobs.split_at_mut(b.step.k);
            let (one, other) = (&mut left[a.step.k], &mut right[0]);
            let stopped = if hit.pressure { self.crowd_presses(one, other, a, b, parts, &hit, &mut pose, &mut spare) }
                else { self.crowd_holds(one, other, a, b, parts, &hit, &mut pose, &mut spare[0]) };
            if stopped { (held[i], held[j]) = (true, true); }
        }
        (self.sim.pose, self.sim.spare) = (pose, spare);
        for p in people {
            let m = &mut mobs[p.step.k];
            if V(m.x - m.px, m.y - m.py, 0.) == p.step.by { continue; }
            self.stops_at_the_shop(m);
            m.room = self.floor.room_of(m.x, m.y);
        }
    }

    fn crowd_presses(&self, a: &mut Mob, b: &mut Mob, one: &Turning<'_>, other: &Turning<'_>, part: [usize; 2], hit: &TurnHit, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> bool {
        let Some((p, q)) = one.now.as_ref().zip(other.now.as_ref()) else { return false };
        let Some((x, y)) = p.parts.get(part[0]).zip(q.parts.get(part[1])) else { return false };
        let f = [a.figure(), b.figure()];
        let Some((l, r)) = a.limp.as_mut().zip(b.limp.as_mut()) else { return false };
        let (a_before, b_before) = (l.limbs.clone(), r.limbs.clone());
        let at = [x.put(hit.local[0]), y.put(hit.local[1])];
        let deep = hit.met.deep.smaller(2. * TURN_STEP) + SEAM;
        if !l.presses_peer(r, f, part, at, hit.met.n, deep, [&a_before, &b_before]) { return false; }
        a.stand(1., pose, spare);
        let a_fits = self.room_fits_crowd(a, p.stand.center, pose);
        b.stand(1., pose, spare);
        if a_fits && self.room_fits_crowd(b, q.stand.center, pose) { return true; }
        if let Some(l) = &mut a.limp { l.limbs = a_before; }
        if let Some(r) = &mut b.limp { r.limbs = b_before; }
        false
    }

    fn crowd_holds(&mut self, a: &mut Mob, b: &mut Mob, one: &Turning<'_>, other: &Turning<'_>, part: [usize; 2], hit: &TurnHit, pose: &mut Vec<Part>, second: &mut Vec<Part>) -> bool {
        let n = hit.met.n;
        let (wa, wb) = (self.crowd_weight(a), self.crowd_weight(b));
        // The contact time is shared. Rewinding only one body might put it inside the other body's last pose.
        if let Some(a_at) = self.crowd_fits(a, one, part[0], hit.local[0], hit.clear, pose)
            && let Some(b_at) = self.crowd_fits(b, other, part[1], hit.local[1], hit.clear, second)
        {
            let previous = a.limp.clone();
            if self.keeps_crowd_contact(a, pose, part[0], a_at, n) {
                if self.keeps_crowd_contact(b, second, part[1], b_at, -n) {
                    if wa + wb > 0. {
                        let speed = hit.closing / (DT * (wa + wb));
                        self.crowd_reel(a, a_at, -n, speed * wa);
                        self.crowd_reel(b, b_at, n, speed * wb);
                    }
                    return true;
                }
                a.limp = previous;
            }
        }
        // A wall that blocks one of the poses, or a figure without a movable bone, leaves the roots to find room.
        let Some((was, now)) = one.now.as_ref().zip(other.now.as_ref()) else { return false };
        let x = Sweep { before: &one.before.stand, now: &was.stand };
        let y = Sweep { before: &other.before.stand, now: &now.stand };
        let levels = self.floor.tall && (a.z - b.z).abs() > SEAM;
        let Some((_, fallback)) = x.meets(&y, a, b, levels, SolveAt::Roots) else { return false };
        self.crowd_pair(a, b, one.step.radius, other.step.radius, fallback.closing, fallback.met)
    }

    fn crowd_fits(&self, m: &Mob, p: &Turning<'_>, part: usize, local: V, clear: f32, pose: &mut Vec<Part>) -> Option<V> {
        let now = p.now.as_ref()?;
        let base = V(0., 0., now.stand.center.2);
        now.at(p.before, clear, pose);
        if !self.room_fits_crowd(m, now.stand.center, pose) { return None; }
        Some(pose.get(part)?.put(local) + base)
    }

    fn room_fits_crowd(&self, m: &Mob, center: V, pose: &[Part]) -> bool {
        let f = m.figure();
        let (wide, tall) = plan(f).size;
        let middle = center + V(0., 0., m.h + tall * 0.5);
        let reach = wide.larger(tall) + m.h + TURN_NEAR;
        if Room::may_meet(&self.floor, middle, reach) {
            let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, middle, reach);
            return !room.stops_pose(f, &m.body, pose, V(0., 0., center.2), center);
        }
        true
    }
}

struct Sweep<'a> { before: &'a Standing, now: &'a Standing }

impl<'a> Sweep<'a> {
    fn parts(&self) -> impl Iterator<Item = (usize, PartSweep<'a>)> + '_ {
        let by = self.now.center - self.before.center;
        self.before.parts.iter().zip(&self.now.parts).enumerate()
            .filter_map(move |(i, (a, b))| Some((i, PartSweep::new(a.as_ref()?, b.as_ref()?, by))))
    }

    fn meets(&self, b: &Self, one: &Mob, other: &Mob, levels: bool, solve: SolveAt) -> Option<([usize; 2], TurnHit)> {
        // The narrow strike sweep owns the active striking surface for this step.
        let parts: Vec<_> = b.parts().filter(|(i, _)| !other.striking_part(*i)).collect();
        let root_motion = (self.now.center - self.before.center) - (b.now.center - b.before.center);
        let pressing = one.limp.is_some() && other.limp.is_some();
        self.parts().filter(|(i, _)| !one.striking_part(*i))
            .flat_map(|(i, x)| parts.iter().filter_map(move |&(j, y)| {
                let hit = match solve {
                    SolveAt::Roots => x.meets(y, root_motion, levels, solve),
                    SolveAt::Pressure => x.pressing(y, levels),
                    SolveAt::Bones => pressing.then(|| x.pressing(y, levels)).flatten().or_else(|| x.meets(y, root_motion, levels, solve)),
                }?;
                Some(([i, j], hit))
            }))
            .min_by(|(_, a), (_, b)| a.met.time.against(&b.met.time).then_with(|| b.met.deep.against(&a.met.deep)))
    }
}

#[derive(Clone, Copy)]
struct PartSweep<'a> { before: &'a Volume, now: &'a Volume, by: V, changes: f32, reach: f32 }

impl<'a> PartSweep<'a> {
    fn new(before: &'a Volume, now: &'a Volume, root_by: V) -> Self {
        let by = now.part.at - before.part.at;
        let sizes = before.edges.into_iter().zip(now.edges);
        let stretch: f32 = sizes.clone().map(|(a, b)| a.len().larger(b.len())).sum();
        let turn: f32 = sizes.map(|(a, b)| (b - a).len()).sum();
        let arm = (before.at - before.part.at).len().larger((now.at - now.part.at).len());
        let turns = [before.part.turn.0, before.part.turn.1, before.part.turn.2].into_iter()
            .zip([now.part.turn.0, now.part.turn.1, now.part.turn.2])
            .map(|(a, b)| (a - b).len()).fold(0., Alike::larger);
        let changes = (by - root_by).len() + turn + (now.local - before.local).len() + arm * turns;
        Self { before, now, by, changes, reach: stretch + arm }
    }

    fn at(self, t: f32) -> Volume {
        let part = Part {
            at: self.before.part.at.lerp(self.now.part.at, t),
            turn: self.before.part.turn.blend(self.now.part.turn, t),
        };
        Volume::new(part, self.before.local.lerp(self.now.local, t), self.before.half.lerp(self.now.half, t))
    }

    fn pressing(self, b: Self, levels: bool) -> Option<TurnHit> {
        let way = b.before.at - self.before.at;
        let now = turn_overlap(self.now, b.now, way, 0.)?;
        if now.deep <= SEAM || levels && now.n.2.abs() >= BEARS_UP { return None; }
        let had = turn_overlap(self.before, b.before, way, TURN_STEP)?;
        // A new face met after sliding free is a fresh contact. Separating faces do not stick.
        if had.n.dot(now.n) < 0.5 || had.deep > now.deep + SEAM { return None; }
        let (a_at, a_local) = nearest(self.now, nearest(b.now, self.now.at).0);
        let (b_at, b_local) = nearest(b.now, a_at);
        let met = Meeting { at: (a_at + b_at) * 0.5, ..now };
        Some(TurnHit { met, clear: 0., closing: 0., local: [a_local, b_local], pressure: true })
    }

    fn meets(self, b: Self, root_motion: V, levels: bool, solve: SolveAt) -> Option<TurnHit> {
        let changes = self.changes + b.changes;
        if changes <= SEAM { return None; }
        let gap = b.before.part.at - self.before.part.at;
        let by = self.by - b.by;
        let next = gap - by * (gap.dot(by) / by.dot(by).larger(SEAM * SEAM)).clamp(0., 1.);
        let reach = self.reach + b.reach;
        if next.dot(next) > reach * reach { return None; }

        let here = |a: &Volume, b: &Volume| match solve {
            SolveAt::Bones => turn_overlap(a, b, gap, 0.),
            SolveAt::Roots => a.meets(b, V::default(), V::default(), V::default(), gap, levels),
            SolveAt::Pressure => None,
        };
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
            if levels && found.n.2.abs() >= BEARS_UP { return None; }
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
            return Some(TurnHit { met: found, clear: low, closing, local: [a_local.1, b_local.1], pressure: false });
        }
        None
    }
}

/// A bone takes the whole contact normal, including its vertical component.
fn turn_overlap(a: &Volume, b: &Volume, way: V, margin: f32) -> Option<Meeting> {
    let gap = b.at - a.at;
    let reach = a.reach + b.reach + margin;
    if gap.dot(gap) > reach * reach { return None; }
    let directions = |p: &Volume| [p.part.turn.0.norm(), p.part.turn.1.norm(), p.part.turn.2.norm()];
    let b_dirs = directions(b);
    let cross = directions(a).into_iter().flat_map(|x| b_dirs.map(|y| x.cross(y)));
    let mut met = Meeting { at: V::default(), n: V::default(), time: 0., deep: f32::MAX };
    for axis in a.faces.into_iter().chain(b.faces).chain(cross) {
        let span = axis.len();
        if span <= SEAM { continue; }
        let dir = axis * (1. / span);
        let from = gap.dot(dir);
        let depth = a.width(dir) + b.width(dir) - from.abs();
        if depth <= -margin { return None; }
        if depth < met.deep {
            let sign = if from.abs() > SEAM { from } else { dir.dot(way) };
            met.n = dir * sign.signum();
            met.deep = depth;
        }
    }
    (met.n != V::default()).then_some(met)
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
        let sweep = PartSweep::new(&before, &now, still);
        let hit = sweep.meets(PartSweep::new(&peer, &peer, still), still, false, SolveAt::Bones).unwrap();
        assert!(hit.clear > 0. && hit.clear < hit.met.time && hit.met.time < 1. && hit.met.n.1 > 0. && hit.closing > 0.);
        assert!(turn_overlap(&sweep.at(hit.clear), &peer, peer.at, 0.).is_none());
        assert!(turn_overlap(&sweep.at(hit.met.time), &peer, peer.at, 0.).is_some());
    }

    #[test]
    fn a_turning_arm_clears_a_peer_above_it() {
        let (before, now, peer) = (arm(-0.5), arm(0.5), peer(0.16));
        let still = V::default();
        assert!(PartSweep::new(&before, &now, still).meets(PartSweep::new(&peer, &peer, still), still, false, SolveAt::Bones).is_none());
    }

    #[test]
    fn an_arm_retreating_from_a_peer_is_left_to_the_root_sweep() {
        let (before, now, peer) = (arm(-0.4), arm(-0.5), peer(0.));
        let (still, walking) = (V::default(), V(0., 0.6, 0.));
        assert!(now.meets(&peer, walking, still, still, peer.at, false).is_none());
        let now = Volume::new(Part { at: now.part.at + walking, ..now.part }, now.local, now.half);
        let a = PartSweep::new(&before, &now, walking);
        let b = PartSweep::new(&peer, &peer, still);
        assert!(a.meets(b, still, false, SolveAt::Bones).is_some());
        assert!(a.meets(b, walking, false, SolveAt::Bones).is_none());
    }

    #[test]
    fn two_crossing_limbs_hold_under_pressure_and_release() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.lab_guard(9.3, 6.5, false);
        world.lab_guard(9.7, 6.5, false);
        let mut mobs = std::mem::take(&mut world.mobs);
        let (left, right) = mobs.split_at_mut(1);
        let (a, b) = (&mut left[0], &mut right[0]);
        let f = a.figure();
        let frame = gem_matter::bones::frame(f);
        let part = frame.bones.iter().find(|p| p.on.is_some() && !p.leg).unwrap().lead as usize;
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let contact_box = |p: &mut Posed| {
            let at = p.parts[part].at + V(0., 0., p.stand.center.2);
            p.stand.parts[part] = Some(Volume::new(Part { at, turn: gem_matter::R::ID }, V::default(), V(0.04, 0.04, 0.04)));
        };
        let mut make = |m: &Mob, y| {
            let mut p = Posed::of(&world, m, &mut pose, &mut spare);
            p.parts[part].at = V(9.5, y, 0.65);
            contact_box(&mut p);
            p
        };
        let (a_was, a_now) = (make(a, 6.1), make(a, 6.9));
        let (b_was, b_now) = (make(b, 6.9), make(b, 6.1));
        fn bound(p: &Posed, part: usize) -> &Volume { p.stand.parts[part].as_ref().unwrap() }
        let still = V::default();
        let hit = PartSweep::new(bound(&a_was, part), bound(&a_now, part), still)
            .meets(PartSweep::new(bound(&b_was, part), bound(&b_now, part), still), still, false, SolveAt::Bones).unwrap();
        let hit = TurnHit { closing: 0.02, ..hit };
        let a_moves = Turning { before: &a_was, now: Some(a_now), step: Step::of(0, a), near: 1. };
        let b_moves = Turning { before: &b_was, now: Some(b_now), step: Step::of(1, b), near: 1. };
        assert!(world.crowd_holds(a, b, &a_moves, &b_moves, [part, part], &hit, &mut pose, &mut spare[0]));

        let roots = [(a.x, a.y), (b.x, b.y)];
        let show = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
            assert_eq!(m.limp.as_ref().unwrap().met, frame.of[part]);
            m.stand(1., pose, spare);
            pose[part].at.1
        };
        let y = [show(a, &mut pose, &mut spare), show(b, &mut pose, &mut spare)];
        assert_eq!(roots, [(9.3, 6.5), (9.7, 6.5)]);
        assert!((y[0] - gem_matter::lerp(6.1, 6.9, hit.clear)).abs() < 0.001, "{y:?}");
        assert!((y[1] - gem_matter::lerp(6.9, 6.1, hit.clear)).abs() < 0.001, "{y:?}");
        assert!(y[0] + 0.079 < y[1]);

        let posed = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
            let mut p = Posed::of(&world, m, pose, spare);
            contact_box(&mut p);
            p
        };
        let bone = frame.of[part] as usize;
        let (am, bm) = (a.mode, b.mode);
        for _ in 0..3 {
            let (a_was, b_was) = (posed(a, &mut pose, &mut spare), posed(b, &mut pose, &mut spare));
            let gap = bound(&b_was, part).at.1 - bound(&a_was, part).at.1;
            let inward = (gap - 0.07) * 0.5;
            let (x, y) = (&mut a.limp.as_mut().unwrap().limbs[bone], &mut b.limp.as_mut().unwrap().limbs[bone]);
            x.at.1 += inward;
            y.at.1 -= inward;
            (x.v.1, y.v.1) = (0.25, -0.25);
            let (a_now, b_now) = (posed(a, &mut pose, &mut spare), posed(b, &mut pose, &mut spare));
            let pressure = PartSweep::new(bound(&a_was, part), bound(&a_now, part), still)
                .pressing(PartSweep::new(bound(&b_was, part), bound(&b_now, part), still), false)
                .unwrap_or_else(|| panic!("lost contact between gaps {gap} and {}", bound(&b_now, part).at.1 - bound(&a_now, part).at.1));
            assert!(pressure.pressure && pressure.closing == 0. && pressure.met.time == 0.);
            let x = Turning { before: &a_was, now: Some(a_now), step: Step::of(0, a), near: 1. };
            let y = Turning { before: &b_was, now: Some(b_now), step: Step::of(1, b), near: 1. };
            assert!(world.crowd_presses(a, b, &x, &y, [part, part], &pressure, &mut pose, &mut spare));
            let held = show(b, &mut pose, &mut spare) - show(a, &mut pose, &mut spare);
            assert!(held > 0.075, "the contact left a gap of {held}");
            assert_eq!((a.mode, b.mode), (am, bm));
            assert_eq!([(a.x, a.y), (b.x, b.y)], roots);
        }
        let (a_was, b_was) = (posed(a, &mut pose, &mut spare), posed(b, &mut pose, &mut spare));
        b.limp.as_mut().unwrap().limbs[bone].at.1 += 0.05;
        let b_now = posed(b, &mut pose, &mut spare);
        let holds = PartSweep::new(bound(&a_was, part), bound(&a_was, part), still)
            .pressing(PartSweep::new(bound(&b_was, part), bound(&b_now, part), still), false);
        assert!(holds.is_none(), "a withdrawing limb stayed attached");
    }
}
