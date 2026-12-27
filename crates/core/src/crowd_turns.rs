//! Contacts made by the motion of the parts, even when neither creature takes a step.

use super::{Meeting, Standing, Step, Volume, crosses_bound};
use crate::blows::Swings;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, crowd::{PRESS_FACES, PRESS_PASSES, REELS_AT, SAME_FACE, SEAM, TURN_NEAR, TURN_PROBES, TURN_REFINE, TURN_STEP}, falls::{BEARS_UP, SETTLES}};
use crate::wall_pose::Room;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Part, V, Zone, plan};
use std::cell::OnceCell;
use std::collections::BTreeSet;

#[path = "crowd_mixed.rs"] mod mixed;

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

struct Posed { stand: Standing, parts: Vec<Part>, before_pressure: Vec<Option<Volume>>, pressure_bounds: OnceCell<Option<(V, V)>> }

impl Posed {
    fn of(world: &World, m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Self {
        Self { stand: Standing::of(world, m, pose, spare), parts: pose.clone(), before_pressure: vec![], pressure_bounds: OnceCell::new() }
    }

    fn at(&self, previous: &Self, t: f32, out: &mut Vec<Part>) {
        let rise = V(0., 0., (previous.stand.center.2 - self.stand.center.2) * (1. - t));
        out.clear();
        out.extend(previous.parts.iter().zip(&self.parts).map(|(a, b)| Part {
            at: a.at.lerp(b.at, t) + rise,
            turn: a.turn.blend(b.turn, t),
        }));
    }

    fn accept(&mut self, pose: &mut Vec<Part>) {
        if self.before_pressure.is_empty() { self.before_pressure.extend_from_slice(&self.stand.parts); }
        self.pressure_bounds = OnceCell::new();
        let rise = V(0., 0., self.stand.center.2);
        for (&part, v) in pose.iter().zip(&mut self.stand.parts) {
            if let Some(body) = v { *body = Volume::new(Part { at: part.at + rise, ..part }, body.local, body.half); }
        }
        std::mem::swap(&mut self.parts, pose);
    }

    fn before_pressure(&self) -> &[Option<Volume>] {
        if self.before_pressure.is_empty() { &self.stand.parts } else { &self.before_pressure }
    }

    fn pressure_bounds(&self) -> Option<(V, V)> {
        *self.pressure_bounds.get_or_init(|| {
            // Every narrow pressure test starts with these same enclosing spheres.
            let mut spheres = self.stand.parts.iter().flatten().map(|v| {
                let r = V(v.reach, v.reach, v.reach);
                (v.at - r, v.at + r)
            });
            let (low, high) = spheres.next()?;
            Some(spheres.fold((low, high), |(low, high), (a, b)| (
                V(low.0.smaller(a.0), low.1.smaller(a.1), low.2.smaller(a.2)),
                V(high.0.larger(b.0), high.1.larger(b.1), high.2.larger(b.2)),
            )))
        })
    }

    fn accept_moved(&mut self, mut moved: Self) {
        moved.before_pressure = std::mem::take(&mut self.before_pressure);
        if moved.before_pressure.is_empty() { moved.before_pressure.extend_from_slice(&self.stand.parts); }
        *self = moved;
    }
}

struct Turning<'a> {
    before: &'a Posed, now: Option<Posed>, motion: Option<Vec<Option<PartMotion>>>, palm: Option<(Zone, usize)>, step: Step, near: f32,
}

impl Turning<'_> {
    fn refresh(&mut self, world: &World, blows: &Swings, m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        if self.now.is_none() {
            let p = Posed::of(world, m, pose, spare);
            self.palm = blows.occupied(m, &world.floor, &p.parts, p.stand.center.2);
            self.now = Some(p);
        }
    }

    fn impacts(&mut self, world: &World, blows: &Swings, m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Sweep<'_> {
        self.refresh(world, blows, m, pose, spare);
        let before = &self.before.stand;
        let now = &self.now.as_ref().unwrap().stand;
        let motion = self.motion.get_or_insert_with(|| {
            let by = now.center - before.center;
            before.parts.iter().zip(&now.parts).map(|(a, b)| Some(PartMotion::of(a.as_ref()?, b.as_ref()?, by))).collect()
        });
        Sweep { before, now, motion: Some(motion), palm: self.palm }
    }
}

struct TurnHit { met: Meeting, clear: f32, closing: f32, local: [V; 2] }

#[derive(Clone, Copy)]
struct Pressure { parts: [usize; 2], bones: [u8; 2], n: V, deep: f32 }

struct PressurePair { actors: [usize; 2], ids: (u32, u32), faces: [Option<(Pressure, f32)>; PRESS_FACES] }

impl PressurePair {
    fn add(&mut self, candidates: [Option<Pressure>; PRESS_FACES]) {
        for face in candidates.into_iter().flatten() {
            if self.faces.iter().flatten().any(|(old, _)| old.parts == face.parts || old.bones == face.bones && old.n.dot(face.n) >= SAME_FACE) { continue; }
            let Some(slot) = self.faces.iter_mut().find(|f| f.is_none()) else { break };
            *slot = Some((face, 2. * TURN_STEP + SEAM));
        }
        self.faces.sort_by_key(|face| face.map_or([usize::MAX; 2], |(f, _)| if self.ids.0 > self.ids.1 { [f.parts[1], f.parts[0]] } else { f.parts }));
    }
}

#[derive(Clone, Copy)]
enum SolveAt { Bones, Roots }

fn takes_room(m: &Mob) -> bool { m.fightable() && m.mode != Mode::Away && m.flung == (0., 0.) }

fn stands_for_pressure(m: &Mob) -> bool { !m.flies() && !m.falling() && m.h <= SETTLES }

fn can_bear_pressure(a: &Mob, b: &Mob) -> bool {
    let bears = |m: &Mob| m.limp.is_some() || stands_for_pressure(m);
    (a.limp.is_some() || b.limp.is_some()) && bears(a) && bears(b)
}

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

    pub(crate) fn crowd_turns(&mut self, mobs: &mut [Mob], before: &CrowdBefore, blows: &Swings) {
        if before.bodies.len() < 2 { return; }
        let mut people: Vec<_> = mobs.iter().enumerate().filter(|(_, m)| takes_room(m)).filter_map(|(i, m)| {
            Some(Turning { before: before.body(m)?, now: None, motion: None, palm: None, step: Step::of(i, m), near: turn_reach(m) })
        }).collect();
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        let mut pairs = vec![];
        let mut hits = vec![];
        for i in 0..people.len() {
            let (left, right) = people.split_at_mut(i + 1);
            let a = &mut left[i];
            for (j, b) in right.iter_mut().enumerate() {
                let (one, other) = (&mobs[a.step.k], &mobs[b.step.k]);
                if !nearby(one, other, a.near + b.near + (a.step.by - b.step.by).len()) { continue; }
                pairs.push([i, i + 1 + j]);
                if before.resolved.contains(&(one.id.smaller(other.id), one.id.larger(other.id))) { continue; }
                let a = a.impacts(self, blows, one, &mut pose, &mut spare);
                let b = b.impacts(self, blows, other, &mut pose, &mut spare);
                let levels = self.floor.tall && (one.z - other.z).abs() > SEAM;
                if let Some((part, hit)) = a.meets(&b, one, other, levels, SolveAt::Bones) && self.crowd_clear(one, other, hit.met.at.2) {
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
            if self.crowd_holds(one, other, a, b, parts, &hit, &mut pose, &mut spare[0]) { (held[i], held[j]) = (true, true); }
        }
        for (i, p) in people.iter_mut().enumerate() {
            if held[i] { p.now = None; }
        }
        self.crowd_pressure(mobs, &mut people, &pairs, blows, &mut pose, &mut spare);
        (self.sim.pose, self.sim.spare) = (pose, spare);
        for p in people {
            let m = &mut mobs[p.step.k];
            if V(m.x - m.px, m.y - m.py, 0.) == p.step.by { continue; }
            self.stops_at_the_shop(m);
            m.room = self.floor.room_of(m.x, m.y);
        }
    }

    fn crowd_pressure(&self, mobs: &mut [Mob], people: &mut [Turning<'_>], pairs: &[[usize; 2]], blows: &Swings, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        let mut contacts = vec![];
        for &[i, j] in pairs {
            let (left, right) = people.split_at_mut(j);
            let (a, b) = (&mut left[i], &mut right[0]);
            let (one, other) = (&mobs[a.step.k], &mobs[b.step.k]);
            if !can_bear_pressure(one, other) { continue; }
            a.refresh(self, blows, one, pose, spare);
            b.refresh(self, blows, other, pose, spare);
            let mut pair = PressurePair { actors: [i, j], ids: (one.id, other.id), faces: [None; PRESS_FACES] };
            pair.add(self.pressure_between(a, b, one, other, false));
            contacts.push(pair);
        }
        contacts.sort_by_key(|p| (p.ids.0.smaller(p.ids.1), p.ids.0.larger(p.ids.1)));
        let mut second = vec![];
        let mut third_poses = vec![];
        let bodies = mobs.len();
        let mut left_to_slide = vec![];
        let mut yielded = vec![];
        for round in 0..PRESS_PASSES {
            let mut changed = false;
            for pair in &mut contacts {
                let [i, j] = pair.actors;
                for (face, left_to_move) in pair.faces.iter_mut().flatten() {
                    if *left_to_move <= SEAM { continue; }
                    {
                        let (left, right) = people.split_at_mut(j);
                        let (a, b) = (&mut left[i], &mut right[0]);
                        let (left, right) = mobs.split_at_mut(b.step.k);
                        let (earlier, from_a) = left.split_at_mut(a.step.k);
                        let (one, between) = from_a.split_first_mut().unwrap();
                        let (other, later) = right.split_first_mut().unwrap();
                        let (Some(x), Some(y)) = (&mut a.now, &mut b.now) else { continue; };
                        if one.striking_parts_for(a.palm)(face.parts[0]) || other.striking_parts_for(b.palm)(face.parts[1]) { continue; }
                        let Some((p, q)) = pressure_boxes(&x.stand, &y.stand, face.parts) else { continue; };
                        let Some(met) = pressed_plane(p, q, face.n) else { continue; };
                        if self.floor.tall && (one.z - other.z).abs() > SEAM && met.n.2.abs() >= BEARS_UP { continue; }
                        let (met, local) = pressure_anchors(p, q, met);
                        if !self.crowd_clear(one, other, met.at.2) { continue; }
                        let depth = (met.deep + SEAM).smaller(*left_to_move);
                        let accepted = match (one.limp.is_some(), other.limp.is_some()) {
                            (true, false) | (false, true) => {
                                // Only an advancing face spends effort farther down the chain.
                                let driven = pressure_boxes(&a.before.stand, &b.before.stand, face.parts).is_some_and(|(p, q)| {
                                    let before = p.width(met.n) + q.width(met.n) - (q.at - p.at).dot(met.n);
                                    met.deep > before + SEAM
                                });
                                let (ak, bk) = (a.step.k, b.step.k);
                                let peers = earlier.iter().enumerate()
                                    .chain(between.iter().enumerate().map(|(k, m)| (ak + 1 + k, m)))
                                    .chain(later.iter().enumerate().map(|(k, m)| (bk + 1 + k, m)));
                                third_poses.resize_with(bodies, || None);
                                left_to_slide.resize(bodies, crate::tuning::crowd::SEPARATE);
                                let roots = [(one.x, one.y), (other.x, other.y)];
                                let accepted = if one.limp.is_some() {
                                    self.crowd_mixed(one, other, x, y, &b.step, ak, driven, face.parts[0], face.parts[1], met.n, depth, local[0], peers,
                                        &left_to_slide, &mut yielded, &mut third_poses, pose, spare)
                                } else {
                                    self.crowd_mixed(other, one, y, x, &a.step, bk, driven, face.parts[1], face.parts[0], -met.n, depth, local[1], peers,
                                        &left_to_slide, &mut yielded, &mut third_poses, pose, spare)
                                };
                                for (k, m, (x, y)) in [(ak, &*one, roots[0]), (bk, &*other, roots[1])] {
                                    left_to_slide[k] = (left_to_slide[k] - V(m.x-x, m.y-y, 0.).len()).larger(0.);
                                }
                                accepted
                            }
                            (true, true) => self.crowd_presses(one, other, x, y, face.parts, met.n, depth, local, pose, &mut second, spare),
                            (false, false) => false,
                        };
                        if !accepted { continue; }
                        if !third_poses.is_empty() {
                            third_poses[a.step.k] = None;
                            third_poses[b.step.k] = None;
                        }
                        a.palm = blows.occupied(one, &self.floor, &x.parts, x.stand.center.2);
                        b.palm = blows.occupied(other, &self.floor, &y.parts, y.stand.center.2);
                        *left_to_move -= depth;
                        changed = true;
                    }
                    for mixed::Yielded { k, posed, .. } in yielded.drain(..) {
                        let m = &mut mobs[k];
                        let actor = people.binary_search_by_key(&k, |p| p.step.k).ok().map(|i| &mut people[i]);
                        let at = posed.stand.center;
                        left_to_slide[k] = (left_to_slide[k] - V(at.0-m.x, at.1-m.y, 0.).len()).larger(0.);
                        third_poses[k] = None;
                        if let Some(p) = actor {
                            p.refresh(self, blows, m, pose, spare);
                            (m.x, m.y) = (at.0, at.1);
                            p.now.as_mut().unwrap().accept_moved(posed);
                            p.palm = blows.occupied(m, &self.floor, &p.now.as_ref().unwrap().parts, at.2);
                        } else {
                            (m.x, m.y) = (at.0, at.1);
                            self.stops_at_the_shop(m);
                            m.room = self.floor.room_of(m.x, m.y);
                        }
                    }
                }
            }
            if !changed || round + 1 == PRESS_PASSES { break; }
            for pair in &mut contacts {
                if pair.faces.iter().all(Option::is_some) { continue; }
                let [i, j] = pair.actors;
                let (a, b) = (&people[i], &people[j]);
                pair.add(self.pressure_between(a, b, &mobs[a.step.k], &mobs[b.step.k], true));
            }
            for p in people.iter_mut().filter_map(|p| p.now.as_mut()) { p.before_pressure.clear(); }
        }
        for p in people.iter_mut().filter_map(|p| p.now.as_mut()) { p.before_pressure.clear(); }
    }

    fn pressure_between(&self, a: &Turning<'_>, b: &Turning<'_>, one: &Mob, other: &Mob, induced: bool) -> [Option<Pressure>; PRESS_FACES] {
        let (Some(x), Some(y)) = (&a.now, &b.now) else { return [None; PRESS_FACES]; };
        let old = if induced {
            if x.before_pressure.is_empty() && y.before_pressure.is_empty() { return [None; PRESS_FACES]; }
            Some([x.before_pressure(), y.before_pressure()])
        } else { None };
        let (Some((lo, hi)), Some((other_lo, other_hi))) = (x.pressure_bounds(), y.pressure_bounds()) else { return [None; PRESS_FACES]; };
        let margin = SEAM + if induced { 0. } else { TURN_STEP };
        let separated = |a: f32, b: f32, c: f32, d: f32| a > d + margin || c > b + margin;
        if separated(lo.0, hi.0, other_lo.0, other_hi.0) || separated(lo.1, hi.1, other_lo.1, other_hi.1)
            || separated(lo.2, hi.2, other_lo.2, other_hi.2) { return [None; PRESS_FACES]; }
        let levels = self.floor.tall && (one.z - other.z).abs() > SEAM;
        let x = Sweep { before: &a.before.stand, now: &x.stand, motion: None, palm: a.palm };
        let y = Sweep { before: &b.before.stand, now: &y.stand, motion: None, palm: b.palm };
        if let Some(old) = old { x.find_pressure(&y, one, other, levels, Some(old)) } else { x.pressure_faces(&y, one, other, levels) }
    }

    fn crowd_presses(&self, a: &mut Mob, b: &mut Mob, p: &mut Posed, q: &mut Posed, part: [usize; 2], n: V, deep: f32, local: [V; 2], pose: &mut Vec<Part>, second: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> bool {
        let Some((x, y)) = p.parts.get(part[0]).zip(q.parts.get(part[1])) else { return false };
        let f = [a.figure(), b.figure()];
        let Some((l, r)) = a.limp.as_mut().zip(b.limp.as_mut()) else { return false };
        let (a_before, b_before) = (l.limbs.clone(), r.limbs.clone());
        let at = [x.put(local[0]), y.put(local[1])];
        if !l.presses_peer(r, f, part, at, n, deep, [&a_before, &b_before]) { return false; }
        a.stand(1., pose, spare);
        b.stand(1., second, spare);
        if self.room_fits_crowd(a, p.stand.center, pose) && self.room_fits_crowd(b, q.stand.center, second) {
            p.accept(pose);
            q.accept(second);
            return true;
        }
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
        let x = Sweep { before: &one.before.stand, now: &was.stand, motion: one.motion.as_deref(), palm: one.palm };
        let y = Sweep { before: &other.before.stand, now: &now.stand, motion: other.motion.as_deref(), palm: other.palm };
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

struct Sweep<'a> { before: &'a Standing, now: &'a Standing, motion: Option<&'a [Option<PartMotion>]>, palm: Option<(Zone, usize)> }

impl<'a> Sweep<'a> {
    fn parts(&self) -> impl Iterator<Item = (usize, PartSweep<'a>)> + '_ {
        let by = self.now.center - self.before.center;
        self.before.parts.iter().zip(&self.now.parts).enumerate()
            .filter_map(move |(i, (a, b))| {
                let (a, b) = (a.as_ref()?, b.as_ref()?);
                let motion = self.motion.and_then(|m| m[i]).unwrap_or_else(|| PartMotion::of(a, b, by));
                Some((i, PartSweep { before: a, now: b, motion }))
            })
    }

    fn meets(&self, b: &Self, one: &Mob, other: &Mob, levels: bool, solve: SolveAt) -> Option<([usize; 2], TurnHit)> {
        // The narrow strike sweep owns the active striking surface for this step.
        let (one_strikes, other_strikes) = (one.striking_parts_for(self.palm), other.striking_parts_for(b.palm));
        let parts: Vec<_> = b.parts().filter(|(i, _)| !other_strikes(*i)).collect();
        let root_motion = (self.now.center - self.before.center) - (b.now.center - b.before.center);
        let loaded = matches!(solve, SolveAt::Bones) && one.limp.is_some() && other.limp.is_some();
        let mixed = matches!(solve, SolveAt::Bones) && !loaded && can_bear_pressure(one, other);
        self.parts().filter(|(i, _)| !one_strikes(*i))
            .flat_map(|(i, x)| parts.iter().filter_map(move |&(j, y)| {
                // The small gap left by pressure is no new strike when the same muscles close it again.
                if loaded && pressure_face((x.before, x.now), (y.before, y.now), levels).is_some_and(|p| p.deep > SEAM) { return None; }
                let hit = x.meets(y, root_motion, levels, solve)?;
                if mixed && hit.closing < REELS_AT * DT && pressure_face((x.before, x.now), (y.before, y.now), levels).is_some_and(|p| p.deep > SEAM) { return None; }
                Some(([i, j], hit))
            }))
            .min_by(|(_, a), (_, b)| a.met.time.against(&b.met.time).then_with(|| b.met.deep.against(&a.met.deep)))
    }

    fn pressure_faces(&self, b: &Self, one: &Mob, other: &Mob, levels: bool) -> [Option<Pressure>; PRESS_FACES] {
        self.find_pressure(b, one, other, levels, None)
    }

    fn find_pressure(&self, b: &Self, one: &Mob, other: &Mob, levels: bool, corrected: Option<[&'a [Option<Volume>]; 2]>) -> [Option<Pressure>; PRESS_FACES] {
        let [a_before, b_before] = corrected.unwrap_or([&self.before.parts, &b.before.parts]);
        let parts = |past: &'a [Option<Volume>], p: &Sweep<'a>, k: usize| Some((past.get(k)?.as_ref()?, p.now.parts.get(k)?.as_ref()?));
        let arms = |m: &Mob| gem_matter::bones::frame(m.figure());
        let (one_strikes, other_strikes) = (one.striking_parts_for(self.palm), other.striking_parts_for(b.palm));
        let (a_frame, b_frame) = (arms(one), arms(other));
        let peers: Vec<_> = b.now.parts.iter().enumerate().filter_map(|(j, _)| {
            if other_strikes(j) { return None; }
            Some((j, parts(b_before, b, j)?))
        }).collect();
        let mut faces: [Option<Pressure>; PRESS_FACES] = [None; PRESS_FACES];
        for i in 0..self.now.parts.len() {
            let Some(a) = parts(a_before, self, i) else { continue };
            if one_strikes(i) { continue; }
            for &(j, b) in &peers {
                let met = if corrected.is_some() { induced_pressure(a, b, levels) } else { pressure_face(a, b, levels) };
                let Some(met) = met else { continue };
                let face = Pressure { parts: [i, j], bones: [a_frame.of[i], b_frame.of[j]], n: met.n, deep: met.deep };
                let replace = faces.iter().position(|p| p.is_some_and(|p| p.bones == face.bones && p.n.dot(face.n) >= SAME_FACE))
                    .or_else(|| faces.iter().position(Option::is_none))
                    .unwrap_or_else(|| (0..PRESS_FACES).min_by(|&a, &b| faces[a].unwrap().deep.against(&faces[b].unwrap().deep)).unwrap());
                if faces[replace].is_none_or(|old| face.deep > old.deep) { faces[replace] = Some(face); }
            }
        }
        faces
    }
}

#[derive(Clone, Copy)]
struct PartMotion { by: V, changes: f32, reach: f32, extent: V }

impl PartMotion {
    fn of(before: &Volume, now: &Volume, root_by: V) -> Self {
        let by = now.part.at - before.part.at;
        let sizes = before.edges.into_iter().zip(now.edges);
        let stretch: f32 = sizes.clone().map(|(a, b)| a.len().larger(b.len())).sum();
        let turn: f32 = sizes.map(|(a, b)| (b - a).len()).sum();
        let arm = (before.at - before.part.at).len().larger((now.at - now.part.at).len());
        let turns = [before.part.turn.0, before.part.turn.1, before.part.turn.2].into_iter()
            .zip([now.part.turn.0, now.part.turn.1, now.part.turn.2])
            .map(|(a, b)| (a - b).len()).fold(0., Alike::larger);
        let changes = (by - root_by).len() + turn + (now.local - before.local).len() + arm * turns;
        Self { by, changes, reach: stretch + arm, extent: before.turn_extent(now) }
    }
}

#[derive(Clone, Copy)]
struct PartSweep<'a> { before: &'a Volume, now: &'a Volume, motion: PartMotion }

impl<'a> PartSweep<'a> {
    #[cfg(test)]
    fn new(before: &'a Volume, now: &'a Volume, root_by: V) -> Self {
        Self { before, now, motion: PartMotion::of(before, now, root_by) }
    }

    fn at(self, t: f32) -> Volume {
        let part = Part {
            at: self.before.part.at.lerp(self.now.part.at, t),
            turn: self.before.part.turn.blend(self.now.part.turn, t),
        };
        Volume::new(part, self.before.local.lerp(self.now.local, t), self.before.half.lerp(self.now.half, t))
    }

    fn meets(self, b: Self, root_motion: V, levels: bool, solve: SolveAt) -> Option<TurnHit> {
        let changes = self.motion.changes + b.motion.changes;
        if changes <= SEAM { return None; }
        let gap = b.before.part.at - self.before.part.at;
        let by = self.motion.by - b.motion.by;
        let end = gap - by;
        let extent = self.motion.extent + b.motion.extent;
        if !crosses_bound(gap.0, end.0, extent.0) || !crosses_bound(gap.1, end.1, extent.1) || !crosses_bound(gap.2, end.2, extent.2) { return None; }
        let next = gap - by * (gap.dot(by) / by.dot(by).larger(SEAM * SEAM)).clamp(0., 1.);
        let reach = self.motion.reach + b.motion.reach;
        if next.dot(next) > reach * reach { return None; }

        let here = |a: &Volume, b: &Volume| match solve {
            SolveAt::Bones => turn_overlap(a, b, gap, 0.),
            SolveAt::Roots => a.meets(b, V::default(), V::default(), V::default(), gap, levels),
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
            return Some(TurnHit { met: found, clear: low, closing, local: [a_local.1, b_local.1] });
        }
        None
    }
}

fn pressure_boxes<'a>(a: &'a Standing, b: &'a Standing, [i, j]: [usize; 2]) -> Option<(&'a Volume, &'a Volume)> {
    Some((a.parts.get(i)?.as_ref()?, b.parts.get(j)?.as_ref()?))
}

fn pressure_face((a, now_a): (&Volume, &Volume), (b, now_b): (&Volume, &Volume), levels: bool) -> Option<Meeting> {
    let way = b.at - a.at;
    let now = turn_overlap(now_a, now_b, way, TURN_STEP)?;
    if levels && now.n.2.abs() >= BEARS_UP { return None; }
    let had = turn_overlap(a, b, way, TURN_STEP)?;
    // Keep an adjacent face available when another contact pushes it back together. A withdrawing face releases.
    (had.n.dot(now.n) >= 0.5 && had.deep <= now.deep + SEAM).then_some(now)
}

/// A correction can bring another face together without giving it a new impact.
fn induced_pressure((a, now_a): (&Volume, &Volume), (b, now_b): (&Volume, &Volume), levels: bool) -> Option<Meeting> {
    let way = b.at - a.at;
    let now = turn_overlap(now_a, now_b, way, 0.)?;
    if now.deep <= SEAM || levels && now.n.2.abs() >= BEARS_UP { return None; }
    turn_overlap(a, b, way, 0.).is_none_or(|old| old.deep <= SEAM).then_some(now)
}

/// A nearby correction can change the shallowest axis without opening the face carrying the pressure.
fn pressed_plane(a: &Volume, b: &Volume, n: V) -> Option<Meeting> {
    let met = turn_overlap(a, b, n, 0.)?;
    let gap = (b.at - a.at).dot(n);
    let deep = a.width(n) + b.width(n) - gap;
    (gap >= -SEAM && deep > SEAM).then_some(Meeting { n, deep, ..met })
}

fn pressure_anchors(a: &Volume, b: &Volume, met: Meeting) -> (Meeting, [V; 2]) {
    let (a_at, a_local) = nearest(a, nearest(b, a.at).0);
    let (b_at, b_local) = nearest(b, a_at);
    (Meeting { at: (a_at + b_at) * 0.5, ..met }, [a_local, b_local])
}

/// A bone takes the whole contact normal, including its vertical component.
fn turn_overlap(a: &Volume, b: &Volume, way: V, margin: f32) -> Option<Meeting> {
    let gap = b.at - a.at;
    let reach = a.reach + b.reach + margin;
    if gap.dot(gap) > reach * reach { return None; }
    if margin <= 0. {
        let e = a.extent + b.extent;
        if gap.0.abs() > e.0 + SEAM || gap.1.abs() > e.1 + SEAM || gap.2.abs() > e.2 + SEAM { return None; }
    }
    let directions = |p: &Volume| [p.part.turn.0.norm(), p.part.turn.1.norm(), p.part.turn.2.norm()];
    let cross = std::iter::once_with(|| (directions(a), directions(b)))
        .flat_map(|(a, b)| a.into_iter().flat_map(move |x| b.map(|y| x.cross(y))));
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
        let a_moves = Turning { before: &a_was, now: Some(a_now), motion: None, palm: None, step: Step::of(0, a), near: 1. };
        let b_moves = Turning { before: &b_was, now: Some(b_now), motion: None, palm: None, step: Step::of(1, b), near: 1. };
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
            let (mut a_now, mut b_now) = (posed(a, &mut pose, &mut spare), posed(b, &mut pose, &mut spare));
            let (x, y) = (bound(&a_now, part), bound(&b_now, part));
            let pressure = pressure_face((bound(&a_was, part), x), (bound(&b_was, part), y), false)
                .unwrap_or_else(|| panic!("lost contact between gaps {gap} and {}", bound(&b_now, part).at.1 - bound(&a_now, part).at.1));
            assert!(pressure.deep > 0. && pressure.time == 0.);
            let (pressure, local) = pressure_anchors(x, y, pressure);
            let depth = pressure.deep.smaller(2. * TURN_STEP) + SEAM;
            assert!(world.crowd_presses(a, b, &mut a_now, &mut b_now, [part, part], pressure.n, depth, local, &mut pose, &mut vec![], &mut spare));
            let held = show(b, &mut pose, &mut spare) - show(a, &mut pose, &mut spare);
            assert!(held > 0.075, "the contact left a gap of {held}");
            assert_eq!((a.mode, b.mode), (am, bm));
            assert_eq!([(a.x, a.y), (b.x, b.y)], roots);
        }
        let (a_was, b_was) = (posed(a, &mut pose, &mut spare), posed(b, &mut pose, &mut spare));
        b.limp.as_mut().unwrap().limbs[bone].at.1 += 0.05;
        let b_now = posed(b, &mut pose, &mut spare);
        let holds = pressure_face((bound(&a_was, part), bound(&a_was, part)), (bound(&b_was, part), bound(&b_now, part)), false);
        assert!(holds.is_none(), "a withdrawing limb stayed attached");
    }

    #[test]
    fn a_fixed_guard_resists_two_neighbours_and_releases_one() {
        two_neighbours(false);
        two_neighbours(true);
    }

    #[test]
    fn a_standing_guard_gives_to_a_loaded_joint_without_falling() {
        for (fixed, reverse) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut world = World::lab(5);
            world.mobs.clear();
            world.lab_guard(9.25, 6.5, false);
            world.lab_guard(9.7, 6.5, false);
            let mut mobs = std::mem::take(&mut world.mobs);
            for m in &mut mobs { m.face = 0.; }
            let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
            let f = mobs[0].figure();
            let frame = gem_matter::bones::frame(f);
            let part = frame.bones.iter().find(|p| p.on.is_some() && !p.leg).unwrap().lead as usize;
            let bone = frame.of[part] as usize;
            let target = Posed::of(&world, &mobs[1], &mut pose, &mut spare);
            let target = target.parts[part];
            let east = V(1., 0., 0.);
            let axis = [target.turn.0, target.turn.1, target.turn.2].into_iter().map(|n| n.norm())
                .map(|n| n * n.dot(east).signum()).max_by(|a, b| a.dot(east).against(&b.dot(east))).unwrap();
            mobs[0].stand_in(&world, 1., &mut pose, &mut spare);
            pose[part] = Part { at: target.at - axis * 0.079, ..target };
            let mut l = crate::tumble::Limp::of(f, &mobs[0].body, &pose, V::default()).unwrap();
            l.limbs[bone].on = None;
            l.limbs[bone].mass *= 8.;
            for limb in &mut l.limbs { if limb.on == Some(bone as u8) { limb.on = None; } }
            mobs[0].limp = Some(Box::new(l));
            if fixed { mobs[1].stuck = DT; }
            if reverse { mobs.reverse(); }
            let (rig, upright) = if reverse { (1, 0) } else { (0, 1) };
            let capture = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
                let mut p = Posed::of(&world, m, pose, spare);
                let fit = Part { at: p.parts[part].at + V(0., 0., p.stand.center.2), turn: target.turn };
                p.stand.parts.iter_mut().for_each(|p| *p = None);
                p.stand.parts[part] = Some(Volume::new(fit, V::default(), V(0.04, 0.04, 0.04)));
                p
            };
            let a = capture(&mobs[rig], &mut pose, &mut spare);
            let b = capture(&mobs[upright], &mut pose, &mut spare);
            let (a, b) = pressure_boxes(&a.stand, &b.stand, [part; 2]).unwrap();
            let place = b.at - axis * (a.width(axis) + b.width(axis) + 0.002);
            let l = &mut mobs[rig].limp.as_mut().unwrap().limbs[bone];
            l.at = l.at + place - a.at;
            let before: Vec<_> = mobs.iter().map(|m| capture(m, &mut pose, &mut spare)).collect();
            let limb = &mut mobs[rig].limp.as_mut().unwrap().limbs[bone];
            limb.at = limb.at + axis * 0.012;
            limb.v = axis * 0.2;
            let bent = limb.at;
            let modes: Vec<_> = mobs.iter().map(|m| (m.mode, m.hp, m.figure())).collect();
            let root = V(mobs[upright].x, mobs[upright].y, 0.);
            let mut people: Vec<_> = mobs.iter().zip(&before).enumerate().map(|(i, (m, before))| {
                Turning { before, now: Some(capture(m, &mut pose, &mut spare)), motion: None, palm: None, step: Step::of(i, m), near: 1. }
            }).collect();
            let faces = world.pressure_between(&people[0], &people[1], &mobs[0], &mobs[1], false);
            let face = faces.iter().flatten().find(|f| f.n.dot(axis).abs() > 0.9).expect("the two parts meet along the push");
            let (a, b) = pressure_boxes(&people[0].now.as_ref().unwrap().stand, &people[1].now.as_ref().unwrap().stand, [part; 2]).unwrap();
            assert!(pressed_plane(a, b, face.n).is_some(), "real overlap is needed to move a body");
            assert!(world.crowd_clear(&mobs[0], &mobs[1], a.at.2), "the witness room must be open");
            world.crowd_pressure(&mut mobs, &mut people, &[[0, 1]], &Swings::default(), &mut pose, &mut spare);
            let body = &mobs[upright];
            let displacement = (V(body.x, body.y, 0.) - root).dot(axis);
            let joint = &mobs[rig].limp.as_ref().unwrap().limbs[bone];
            assert!(if fixed { displacement == 0. } else { displacement > SEAM }, "fixed {fixed}, reversed {reverse}, shift {displacement}");
            assert!((joint.at - bent).dot(axis) < -SEAM && joint.v.dot(axis) < 0.2);
            assert!(body.limp.is_none());
            assert_eq!(modes, mobs.iter().map(|m| (m.mode, m.hp, m.figure())).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_settling_joint_passes_pressure_to_a_clear_neighbour() {
        let mut world = World::lab(5);
        world.mobs.clear();
        let roots = [(9.2, 6.5), (9.5, 6.5), (9.8, 6.5)];
        for (x, y) in roots { world.lab_guard(x, y, false); }
        let mut mobs = std::mem::take(&mut world.mobs);
        let f = mobs[0].figure();
        let frame = gem_matter::bones::frame(f);
        let part = frame.bones.iter().find(|p| p.on.is_some() && !p.leg).unwrap().lead as usize;
        let bone = frame.of[part] as usize;
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        for (i, m) in mobs.iter_mut().enumerate() {
            m.face = 0.;
            m.stand_in(&world, 1., &mut pose, &mut spare);
            pose[part] = Part { at: V(9.5, 6.5, 0.65), turn: gem_matter::R::ID };
            let mut rig = crate::tumble::Limp::of(f, &m.body, &pose, V::default()).unwrap();
            // Hold the other joints out of this contact so that the requested load faces only one way.
            rig.limbs[bone].on = None;
            for l in &mut rig.limbs { if l.on == Some(bone as u8) { l.on = None; } }
            if i == 0 { rig.limbs[bone].mass *= 4.; }
            m.limp = Some(Box::new(rig));
        }
        let capture = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
            let mut p = Posed::of(&world, m, pose, spare);
            let shape = Part { at: p.parts[part].at + V(0., 0., p.stand.center.2), ..p.parts[part] };
            p.stand.parts.iter_mut().for_each(|p| *p = None);
            p.stand.parts[part] = Some(Volume::new(shape, V::default(), V(0.04, 0.04, 0.04)));
            p
        };
        let direction = V(1., 0., 0.);
        fn witness(p: &Posed, part: usize) -> &Volume { p.stand.parts[part].as_ref().unwrap() }
        let start = capture(&mobs[0], &mut pose, &mut spare);
        let shape = witness(&start, part);
        let n = shape.faces.into_iter().map(|a| a.norm()).map(|a| a * a.dot(direction).signum())
            .max_by(|a, b| a.dot(direction).against(&b.dot(direction))).unwrap();
        let gap = shape.width(n) * 2.;
        let centers = [shape.at, shape.at + n * (gap - 0.017), shape.at + n * (gap * 2. + 0.031)];
        for (m, at) in mobs.iter_mut().zip(centers) {
            let seen = capture(m, &mut pose, &mut spare);
            let l = &mut m.limp.as_mut().unwrap().limbs[bone];
            l.at = l.at + at - witness(&seen, part).at;
        }
        let before: Vec<_> = mobs.iter().map(|m| capture(m, &mut pose, &mut spare)).collect();
        for (m, by) in mobs[1..].iter_mut().zip([0.003, 0.039]) {
            let l = &mut m.limp.as_mut().unwrap().limbs[bone];
            l.at = l.at - n * by;
        }
        let mut people: Vec<_> = mobs.iter().zip(&before).enumerate().map(|(i, (m, before))| {
            Turning { before, now: Some(capture(m, &mut pose, &mut spare)), motion: None, palm: None, step: Step::of(i, m), near: 1. }
        }).collect();
        assert!(world.pressure_between(&people[0], &people[1], &mobs[0], &mobs[1], false).iter().any(Option::is_some));
        assert!(world.pressure_between(&people[1], &people[2], &mobs[1], &mobs[2], false).iter().all(Option::is_none));
        let b = witness(people[1].now.as_ref().unwrap(), part);
        let c = witness(people[2].now.as_ref().unwrap(), part);
        assert!(turn_overlap(b, c, n, TURN_STEP).is_none(), "the third guard starts outside the warm-contact seam");
        let at = c.at;
        let states: Vec<_> = mobs.iter().map(|m| (m.mode, m.hp)).collect();
        world.crowd_pressure(&mut mobs, &mut people, &[[0, 1], [1, 2]], &Swings::default(), &mut pose, &mut spare);
        let by = (witness(people[2].now.as_ref().unwrap(), part).at - at).dot(n);
        assert!(by > 0.001, "the third guard's joint moved only {by}");
        for ((m, root), &state) in mobs.iter().zip(roots).zip(&states) {
            assert_eq!((m.x, m.y), root);
            assert_eq!((m.mode, m.hp), state);
        }
    }

    fn two_neighbours(reverse_ids: bool) {
        let mut world = World::lab(5);
        world.mobs.clear();
        let roots = [(9.6, 6.5), (9.3, 6.5), (9.6, 6.8)];
        for (x, y) in roots { world.lab_guard(x, y, false); }
        let mut mobs = std::mem::take(&mut world.mobs);
        if reverse_ids {
            let (a, c) = (mobs[0].id, mobs[2].id);
            (mobs[0].id, mobs[2].id) = (c, a);
        }
        let f = mobs[0].figure();
        let frame = gem_matter::bones::frame(f);
        let part = frame.bones.iter().find(|p| p.on.is_some() && !p.leg).unwrap().lead as usize;
        let bone = frame.of[part] as usize;
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let (middle, west, north) = (V(9.5, 6.5, 0.65), V(-1., 0., 0.), V(0., 1., 0.));
        let at = [middle, middle + west * 0.081 + V(0., 0., -0.052), middle + north * 0.081 + V(0., 0., 0.052)];
        for (m, at) in mobs.iter_mut().zip(at) {
            m.stand_in(&world, 1., &mut pose, &mut spare);
            pose[part] = Part { at, turn: gem_matter::R::ID };
            m.limp = crate::tumble::Limp::of(f, &m.body, &pose, V::default()).map(Box::new);
        }
        let capture = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
            let mut p = Posed::of(&world, m, pose, spare);
            let shape = Part { at: p.parts[part].at + V(0., 0., p.stand.center.2), ..p.parts[part] };
            p.stand.parts.iter_mut().for_each(|p| *p = None);
            p.stand.parts[part] = Some(Volume::new(shape, V::default(), V(0.04, 0.04, 0.04)));
            p
        };
        let volume = |p: &Posed| p.stand.parts[part].as_ref().unwrap().at;
        for tick in 0..4 {
            let before: Vec<_> = mobs.iter().map(|m| capture(m, &mut pose, &mut spare)).collect();
            for (i, n) in [(1, west), (2, north)] {
                let gap = (volume(&before[i]) - volume(&before[0])).dot(n);
                let l = &mut mobs[i].limp.as_mut().unwrap().limbs[bone];
                if tick == 3 && i == 1 { l.at = l.at + n * 0.07; l.v = n * 0.5; }
                else { l.at = l.at - n * (gap - 0.07); l.v = -n * 0.5; }
            }
            let mut people: Vec<_> = mobs.iter().zip(&before).enumerate().map(|(i, (m, before))| {
                Turning { before, now: Some(capture(m, &mut pose, &mut spare)), motion: None, palm: None, step: Step::of(i, m), near: 1. }
            }).collect();
            let sweep = |i: usize| Sweep { before: &people[i].before.stand, now: &people[i].now.as_ref().unwrap().stand, motion: None, palm: None };
            for i in [1, 2] { assert!(sweep(0).meets(&sweep(i), &mobs[0], &mobs[i], false, SolveAt::Bones).is_none()); }
            let withdrawn = mobs[1].limp.as_ref().unwrap().limbs[bone].at;
            world.crowd_pressure(&mut mobs, &mut people, &[[0, 1], [0, 2]], &Swings::default(), &mut pose, &mut spare);
            let center = volume(people[0].now.as_ref().unwrap());
            for (i, n) in [(1, west), (2, north)] {
                let gap = (volume(people[i].now.as_ref().unwrap()) - center).dot(n);
                assert!(gap > 0.074, "reversed IDs {reverse_ids}, tick {tick}, neighbour {i}: gap {gap}");
            }
            assert!(mobs.iter().zip(roots).all(|(m, root)| (m.x, m.y) == root));
            if tick == 3 { assert_eq!(mobs[1].limp.as_ref().unwrap().limbs[bone].at, withdrawn); }
        }
    }

    #[test]
    fn the_same_guards_hold_two_faces_and_release_one() {
        let mut world = World::lab(5);
        world.mobs.clear();
        let roots = [(9.3, 6.5), (9.7, 6.5)];
        for (x, y) in roots { world.lab_guard(x, y, false); }
        let mut mobs = std::mem::take(&mut world.mobs);
        let f = mobs[0].figure();
        let frame = gem_matter::bones::frame(f);
        let bones = [Zone::ArmL, Zone::ArmR].map(|arm| {
            let slot = plan(f).slots.iter().find(|p| p.zone == arm).unwrap();
            frame.of[slot.part as usize] as usize
        });
        assert_ne!(bones[0], bones[1]);
        let parts = bones.map(|k| frame.bones[k].lead as usize);
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let centers = [V(9.5, 6.32, 0.65), V(9.5, 6.68, 0.78)];
        for (i, m) in mobs.iter_mut().enumerate() {
            m.face = 0.;
            m.stand_in(&world, 1., &mut pose, &mut spare);
            let away = [V(-0.081, 0., 0.), V(0., 0.081, 0.)];
            for k in 0..2 { pose[parts[k]] = Part { at: centers[k] + away[k] * i as f32, turn: gem_matter::R::ID }; }
            m.limp = crate::tumble::Limp::of(f, &m.body, &pose, V::default()).map(Box::new);
        }
        let capture = |m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
            let mut p = Posed::of(&world, m, pose, spare);
            p.stand.parts.iter_mut().for_each(|p| *p = None);
            for part in parts {
                let shape = Part { at: p.parts[part].at + V(0., 0., p.stand.center.2), ..p.parts[part] };
                p.stand.parts[part] = Some(Volume::new(shape, V::default(), V(0.04, 0.04, 0.04)));
            }
            p
        };
        fn witness(p: &Posed, part: usize) -> &Volume { p.stand.parts[part].as_ref().unwrap() }
        let states: Vec<_> = mobs.iter().map(|m| (m.mode, m.hp)).collect();
        let toward = [V(-1., 0., 0.), V(0., 1., 0.)];
        let mut run = |release| {
            let fitted: Vec<_> = mobs.iter().map(|m| capture(m, &mut pose, &mut spare)).collect();
            let normals = [0, 1].map(|k| {
                let p = witness(&fitted[0], parts[k]);
                p.faces.into_iter().map(|axis| axis.norm()).map(|n| n * n.dot(toward[k]).signum())
                    .max_by(|a, b| a.dot(toward[k]).against(&b.dot(toward[k]))).unwrap()
            });
            let mut placed = fitted[1].parts.clone();
            for (k, n) in normals.into_iter().enumerate() {
                let (a, b) = (witness(&fitted[0], parts[k]), witness(&fitted[1], parts[k]));
                let by = a.at - b.at + n * (a.width(n) + b.width(n) + 10. * SEAM);
                for (p, bone) in placed.iter_mut().zip(&frame.of) {
                    if *bone as usize == bones[k] { p.at = p.at + by; }
                }
            }
            mobs[1].limp = crate::tumble::Limp::of(f, &mobs[1].body, &placed, V::default()).map(Box::new);
            let before: Vec<_> = mobs.iter().map(|m| capture(m, &mut pose, &mut spare)).collect();
            for (k, n) in normals.into_iter().enumerate() {
                let l = &mut mobs[1].limp.as_mut().unwrap().limbs[bones[k]];
                if release && k == 0 { l.at = l.at + n * 0.1; l.v = n * 0.5; }
                else { l.at = l.at - n * 0.01; l.v = -n * 0.5; }
            }
            let mut people: Vec<_> = mobs.iter().zip(&before).enumerate().map(|(i, (m, before))| {
                Turning { before, now: Some(capture(m, &mut pose, &mut spare)), motion: None, palm: None, step: Step::of(i, m), near: 1. }
            }).collect();
            let sweep = |i: usize| Sweep { before: &people[i].before.stand, now: &people[i].now.as_ref().unwrap().stand, motion: None, palm: None };
            let (a, b) = (sweep(0), sweep(1));
            let faces = a.pressure_faces(&b, &mobs[0], &mobs[1], false);
            assert_eq!(faces.iter().flatten().count(), if release { 1 } else { 2 });
            for (k, n) in normals.into_iter().enumerate().skip(usize::from(release)) {
                assert!(faces.iter().flatten().any(|face| face.parts == [parts[k]; 2] && face.n.dot(n) > 0.9),
                    "release {release}, patch {:?} points {n:?}, got {:?}",
                    [parts[k]; 2], faces.iter().flatten().map(|face| (face.parts, face.n, face.deep)).collect::<Vec<_>>());
            }
            if let [Some(a), Some(b), ..] = faces { assert!(a.n.dot(b.n).abs() < SAME_FACE); }
            assert!(a.meets(&b, &mobs[0], &mobs[1], false, SolveAt::Bones).is_none());
            world.crowd_pressure(&mut mobs, &mut people, &[[0, 1]], &Swings::default(), &mut pose, &mut spare);
            let (a, b) = (people[0].now.as_ref().unwrap(), people[1].now.as_ref().unwrap());
            for (k, n) in normals.into_iter().enumerate() {
                let (p, q) = (witness(a, parts[k]), witness(b, parts[k]));
                let gap = (q.at - p.at).dot(n);
                if release && k == 0 {
                    assert!(turn_overlap(p, q, n, 0.).is_none(), "the released parts still overlap, gap {gap}");
                } else {
                    let deep = p.width(n) + q.width(n) - gap;
                    assert!(deep < 0.006, "release {release}, patch {k}: depth {deep}");
                }
            }
            for ((m, root), &state) in mobs.iter().zip(roots).zip(&states) {
                assert_eq!((m.x, m.y), root);
                assert_eq!((m.mode, m.hp), state);
            }
        };
        run(false);
        run(true);
    }
}
