//! A loaded joint can press against a body that still stands on its feet.

use super::{Posed, Step, can_bear_pressure, nearby, pressure_anchors, takes_room, turn_overlap, turn_reach};
use super::super::Standing;
use crate::state::{Mob, World};
use crate::tumble::LimbStop;
use crate::tuning::{DT, crowd::{SEAM, TURN_NEAR}};
use crate::wall_pose::Room;
use gem_matter::same::Alike;
use gem_matter::{Part, V, plan};

impl World {
    pub(super) fn crowd_mixed<'a>(&self, rig: &mut Mob, upright: &mut Mob, p: &mut Posed, q: &mut Posed, step: &Step, part: usize, n: V, depth: f32, local: V, peers: impl Iterator<Item = (usize, &'a Mob)>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> bool {
        if !can_bear_pressure(rig, upright) { return false; }
        let Some(l) = &rig.limp else { return false; };
        let Some(anchor) = p.parts.get(part) else { return false; };
        let at = anchor.put(local);
        let f = rig.figure();
        let Some(joint_weight) = l.peer_gives(f, part, at, n) else { return false; };
        let before = l.limbs.clone();
        let root = (upright.x, upright.y);
        let weight = self.crowd_weight(upright);
        let axis = V(n.0, n.1, 0.);
        let flat = axis.len();
        let moved = if flat > SEAM && weight > 0. {
            let far = depth * weight * flat / (joint_weight + weight * flat * flat);
            self.moves_standing_peer(upright, q, axis * (1. / flat), far, step.radius, peers, fitted, pose, spare)
        } else { None };
        let gave = V(upright.x - root.0, upright.y - root.1, 0.).dot(n).clamp(0., depth);
        // The displacement that makes room is not velocity. Only the already accepted step can drive this contact.
        let flow = if weight > 0. { step.by.dot(n) / DT } else { 0. };
        let stop = LimbStop { part, at, into: n, flow };
        let solved = rig.limp.as_mut().unwrap().presses_upright(f, stop, depth - gave, &before);
        rig.stand(1., pose, spare);
        if solved && self.room_fits_crowd(rig, p.stand.center, pose) {
            p.accept(pose);
            if let Some(moved) = moved { q.accept_moved(moved); }
            return true;
        }
        (upright.x, upright.y) = root;
        rig.limp.as_mut().unwrap().limbs = before;
        false
    }

    fn moves_standing_peer<'a>(&self, m: &mut Mob, old: &Posed, dir: V, far: f32, radius: f32, peers: impl Iterator<Item = (usize, &'a Mob)>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Option<Posed> {
        let root = old.stand.center;
        self.crowd_slide(m, dir, radius, far);
        let by = V(m.x - root.0, m.y - root.1, 0.);
        let along = by.dot(dir);
        if along <= SEAM { (m.x, m.y) = (root.0, root.1); return None; }

        let f = m.figure();
        let (wide, tall) = plan(f).size;
        let middle = root + V(0., 0., m.h + tall * 0.5);
        let rise = if self.floor.tall { 0. } else { self.floor.ground_at(m.x, m.y) - root.2 };
        let travel = V(by.0, by.1, rise);
        let reach = wide.larger(tall) + m.h + TURN_NEAR + travel.len();
        let mut fraction = 1.;
        if Room::may_meet(&self.floor, middle, reach) {
            let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, middle, reach);
            fraction = room.translation_room(f, &m.body, &old.parts, V(0., 0., root.2), travel);
        }
        let near = turn_reach(m) + by.len();
        let mut obstructions = vec![];
        for (k, peer) in peers.filter(|(_, p)| takes_room(p) && nearby(m, p, near + turn_reach(p))) {
            if fraction * along <= SEAM { break; }
            let other = fitted[k].get_or_insert_with(|| Standing::of(self, peer, pose, spare));
            let gap = other.center - root;
            let between = |gap: f32, by: f32| gap.clamp(0f32.smaller(by), 0f32.larger(by));
            let near = gap - V(between(gap.0, by.0), between(gap.1, by.1), 0.);
            if !old.stand.neighbors(other, near) { continue; }
            if let Some(met) = old.stand.meets_with_rise(other, m, peer, travel, true, self.floor.tall, rise)
                && self.crowd_clear(m, peer, met.at.2)
            {
                fraction = fraction.smaller((met.time - SEAM / by.len()).larger(0.));
            }
            obstructions.push((peer, k));
        }
        let accepted = by * fraction;
        (m.x, m.y) = (root.0 + accepted.0, root.1 + accepted.1);
        if accepted.dot(dir) > SEAM {
            let moved = Posed::of(self, m, pose, spare);
            // Fitting near a wall can also turn a part. Check the fitted result as well as the root sweep.
            if self.room_fits_crowd(m, moved.stand.center, &moved.parts)
                && obstructions.iter().all(|(peer, k)| !presses_further(&old.stand, &moved.stand, fitted[*k].as_ref().unwrap(),
                    by, |z| self.crowd_clear(m, peer, z)))
            { return Some(moved); }
        }
        (m.x, m.y) = (root.0, root.1);
        None
    }
}

fn presses_further(was: &Standing, now: &Standing, other: &Standing, by: V, clear: impl Fn(f32) -> bool) -> bool {
    if !now.neighbors(other, other.center - now.center) { return false; }
    now.parts.iter().zip(&was.parts).any(|(b, a)| {
        b.as_ref().is_some_and(|b| other.parts.iter().flatten().any(|c| {
            turn_overlap(b, c, by, 0.).is_some_and(|new| {
                new.deep > SEAM && a.as_ref().and_then(|a| turn_overlap(a, c, by, 0.)).is_none_or(|old| new.deep > old.deep + SEAM)
                    && clear(pressure_anchors(b, c, new).0.at.2)
            })
        }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Volume;
    use gem_matter::R;

    #[test]
    fn a_sliding_part_can_meet_a_peer_as_the_ground_rises() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.lab_guard(9.25, 6.5, false);
        world.lab_guard(9.55, 6.5, false);
        let mut moving = world.mobs[0].clone();
        let blocker = &world.mobs[1];
        let half = V(0.04, 0.04, 0.04);
        let posed = |m: &Mob, z| Standing {
            parts: vec![Some(Volume::new(Part { at: V(m.x, m.y, z), turn: R::ID }, V::default(), half))],
            center: V(m.x, m.y, 0.),
            reach: (half.0, half.1),
        };
        let before = posed(&moving, 0.3);
        let other = posed(blocker, 0.49);
        moving.x += 0.3;
        assert!(before.meets(&other, &moving, blocker, V(0.3, 0., 0.), true, false).is_none());
        let found = before.meets_with_rise(&other, &moving, blocker, V(0.3, 0., 0.2), true, false, 0.2)
            .expect("the climbing part hits the peer before the whole slide");
        assert!(found.time > 0. && found.time < 1.);
    }

    #[test]
    fn a_standing_guard_cannot_be_pushed_through_another() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.floor.things.clear();
        world.lab_guard(9.25, 6.5, false);
        world.lab_guard(9.7, 6.5, false);
        let mut m = world.mobs[0].clone();
        let mut blocker = world.mobs[1].clone();
        m.face = 0.;
        blocker.face = 0.;
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let before = Posed::of(&world, &m, &mut pose, &mut spare);
        let far = 0.04;
        let dir = V(1., 0., 0.);
        let by = dir * far;
        let mut beyond = m.clone();
        beyond.x += far;
        let beyond = Standing::of(&world, &beyond, &mut pose, &mut spare);
        let at = (12..=80).rev().find_map(|k| {
            blocker.x = m.x + k as f32 * 0.01;
            let other = Standing::of(&world, &blocker, &mut pose, &mut spare);
            (world.crowd_clear(&m, &blocker, before.stand.center.2 + m.h)
                && presses_further(&before.stand, &beyond, &other, by, |_| true)).then_some(other)
        }).expect("a guard whose fitted parts block the proposed slide");
        let r = Step::of(0, &m).radius;
        let mut free = m.clone();
        world.moves_standing_peer(&mut free, &before, dir, far, r, std::iter::empty(), &mut [], &mut pose, &mut spare).expect("an open slide");
        world.moves_standing_peer(&mut m, &before, dir, far, r, std::iter::once((0, &blocker)), &mut [None], &mut pose, &mut spare);
        assert!(m.x + SEAM < free.x, "blocked {}, free {}", m.x, free.x);
        let new = Standing::of(&world, &m, &mut pose, &mut spare);
        assert!(!presses_further(&before.stand, &new, &at, by, |_| true), "the relocated guard may not enter the resting one");
    }
}
