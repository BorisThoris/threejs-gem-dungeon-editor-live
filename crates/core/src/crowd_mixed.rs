//! A loaded joint can press against a body that still stands on its feet.

use super::{Posed, Step, can_bear_pressure, nearby, pressure_anchors, takes_room, turn_overlap, turn_reach};
use super::super::Standing;
use crate::state::{Mob, World};
use crate::tumble::LimbStop;
use crate::tuning::{DT, crowd::{CHAIN_PASSES, SAME_FACE, SEAM, TURN_NEAR}};
use crate::wall_pose::Room;
use gem_matter::same::{Alike, Same};
use gem_matter::{Part, V, plan};

/// An onward root move that can be installed only if the initiating contact also fits.
pub(super) struct Yielded { pub(super) k: usize, pub(super) posed: Posed, before: Standing, body: Mob, by: V }
#[derive(Clone, Copy)]
struct Block { k: usize, id: u32, at: f32, gap: f32, left: f32, n: V }

impl World {
    pub(super) fn crowd_mixed<'a>(&self, rig: &mut Mob, upright: &mut Mob, p: &mut Posed, q: &mut Posed, step: &Step, source: usize, driven: bool, part: usize, peer_part: usize, n: V, depth: f32, local: V, peers: impl Iterator<Item = (usize, &'a Mob)> + Clone, left: &[f32], yielded: &mut Vec<Yielded>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> bool {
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
            let far = (depth * weight * flat / (joint_weight + weight * flat * flat)).smaller(left[step.k]);
            let dir = axis * (1. / flat);
            let (mut advance, block) = self.standing_slide(upright, q, dir, far, step.radius, peers.clone(), driven, &[], fitted, pose, spare);
            if let Some(block) = block.filter(|_| driven) {
                let clipped = (upright.x, upright.y);
                (upright.x, upright.y) = root;
                let carried = {
                    let mut scene = vec![(step.k, &*upright), (source, &*rig)];
                    for (k, peer) in peers.clone() { scene.push((k, peer)); }
                    self.carries_pressure(&scene, upright, dir, block, CHAIN_PASSES, left, yielded, fitted, pose, spare)
                };
                if carried {
                    let (retry, _) = self.standing_slide(upright, q, dir, far, step.radius, peers.clone(), false, yielded, fitted, pose, spare);
                    let by = V(upright.x - root.0, upright.y - root.1, 0.);
                    if V(upright.x - clipped.0, upright.y - clipped.1, 0.).dot(dir) > SEAM
                        && reaches_shifted_peer(block, by, yielded)
                    { advance = retry; }
                    else { yielded.clear(); (upright.x, upright.y) = clipped; }
                } else { (upright.x, upright.y) = clipped; }
            }
            advance
        } else { None };
        let gave = moved.as_ref().and_then(|next| {
            let from = q.stand.parts.get(peer_part)?.as_ref()?;
            let to = next.stand.parts.get(peer_part)?.as_ref()?;
            Some(((to.at - from.at).dot(n) + from.width(n) - to.width(n)).clamp(0., depth))
        }).unwrap_or(0.);
        // The displacement that makes room is not velocity. Only the already accepted step can drive this contact.
        let flow = if weight > 0. { step.by.dot(n) / DT } else { 0. };
        let stop = LimbStop { part, at, into: n, flow };
        let solved = rig.limp.as_mut().unwrap().presses_upright(f, stop, depth - gave, &before);
        rig.stand(1., pose, spare);
        let fits = solved && self.room_fits_crowd(rig, p.stand.center, pose);
        let clears_tail = yielded.is_empty() || {
            // The final joint bend still has to clear creatures moved farther down the chain.
            let end = Standing::from_parts(rig, p.stand.center, pose);
            yielded.iter().all(|next| !presses_further(&p.stand, &end, &next.before, &next.posed.stand, n,
                |z| self.crowd_clear(rig, &next.body, z)))
        };
        if fits && clears_tail {
            p.accept(pose);
            if let Some(moved) = moved { q.accept_moved(moved); }
            return true;
        }
        (upright.x, upright.y) = root;
        rig.limp.as_mut().unwrap().limbs = before;
        let tried_chain = !yielded.is_empty();
        yielded.clear();
        // Rejected onward travel leaves the original wall and body limits in force.
        tried_chain && self.crowd_mixed(rig, upright, p, q, step, source, false, part, peer_part, n, depth, local, peers, left, yielded, fitted, pose, spare)
    }

    /// Make the tail's path first, then test each earlier body against the accepted tail.
    fn carries_pressure(&self, scene: &[(usize, &Mob)], upstream: &Mob, dir: V, block: Block, hops: usize, left: &[f32], yielded: &mut Vec<Yielded>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> bool {
        if hops == 0 || block.n.dot(dir) < SAME_FACE { return false; }
        let Some((_, peer)) = scene.iter().find(|(k, _)| *k == block.k) else { return false; };
        if peer.limp.is_some() || !super::stands_for_pressure(peer) || peer.rooted()
            || V(peer.x - upstream.x, peer.y - upstream.y, 0.).dot(dir) <= SEAM { return false; }
        let weight = self.crowd_weight(peer);
        if weight <= 0. { return false; }
        let far = (block.left * block.n.dot(dir) * weight / (weight + self.crowd_weight(upstream))).smaller(left[block.k]);
        if far <= SEAM { return false; }
        let mut trial = (*peer).clone();
        let old = Posed::of(self, peer, pose, spare);
        let step = Step::of(block.k, peer);
        let peers = || scene.iter().copied().filter(|(k, _)| *k != block.k);
        let (mut advance, next) = self.standing_slide(&mut trial, &old, dir, far, step.radius, peers(), hops > 1, yielded, fitted, pose, spare);
        if let Some(next) = next {
            let count = yielded.len();
            let clipped = (trial.x, trial.y);
            if self.carries_pressure(scene, peer, dir, next, hops - 1, left, yielded, fitted, pose, spare) {
                (trial.x, trial.y) = (peer.x, peer.y);
                let (retry, _) = self.standing_slide(&mut trial, &old, dir, far, step.radius, peers(), false, yielded, fitted, pose, spare);
                let by = V(trial.x - peer.x, trial.y - peer.y, 0.);
                if V(trial.x - clipped.0, trial.y - clipped.1, 0.).dot(dir) > SEAM && reaches_shifted_peer(next, by, yielded) { advance = retry; }
                else { yielded.truncate(count); (trial.x, trial.y) = clipped; }
            }
        }
        let Some(posed) = advance else { return false; };
        let by = V(trial.x - peer.x, trial.y - peer.y, 0.);
        yielded.push(Yielded { k: block.k, body: trial, before: old.stand, posed, by });
        true
    }

    fn standing_slide<'a>(&self, m: &mut Mob, old: &Posed, dir: V, far: f32, radius: f32, peers: impl Iterator<Item = (usize, &'a Mob)>, discover: bool, yielded: &[Yielded], fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> (Option<Posed>, Option<Block>) {
        let root = old.stand.center;
        self.crowd_slide(m, dir, radius, far);
        let by = V(m.x - root.0, m.y - root.1, 0.);
        let along = by.dot(dir);
        if along <= SEAM { (m.x, m.y) = (root.0, root.1); return (None, None); }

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
        if fraction * along <= SEAM { (m.x, m.y) = (root.0, root.1); return (None, None); }
        let room_fraction = fraction;
        let mut block: Option<Block> = None;
        let near = turn_reach(m) + by.len();
        let mut obstructions = vec![];
        for (k, peer) in peers {
            if fraction * along <= SEAM {
                if !discover { break; }
                if block.is_some_and(|b| b.at == 0. && peer.id >= b.id) { continue; }
            }
            let moved = yielded.iter().find(|p| p.k == k);
            let peer = moved.map_or(peer, |p| &p.body);
            if !takes_room(peer) || !nearby(m, peer, near + turn_reach(peer)) { continue; }
            let other = match moved {
                Some(p) => &p.posed.stand,
                None => fitted[k].get_or_insert_with(|| Standing::of(self, peer, pose, spare)),
            };
            let gap = other.center - root;
            let between = |gap: f32, by: f32| gap.clamp(0f32.smaller(by), 0f32.larger(by));
            let near = gap - V(between(gap.0, by.0), between(gap.1, by.1), 0.);
            if !old.stand.neighbors(other, near) { continue; }
            if let Some(met) = old.stand.meets_with_rise(other, m, peer, travel, true, self.floor.tall, rise)
                && self.crowd_clear(m, peer, met.at.2)
            {
                fraction = fraction.smaller((met.time - SEAM / by.len()).larger(0.));
                if discover && met.time < room_fraction && block.is_none_or(|b| met.time.against(&b.at).then_with(|| peer.id.cmp(&b.id)).is_lt()) {
                    let along = by.dot(met.n);
                    block = Some(Block { k, id: peer.id, at: met.time, gap: met.time * along, left: (room_fraction - met.time) * along, n: met.n });
                }
            }
            obstructions.push((peer, k, moved));
        }
        let accepted = by * fraction;
        let at = (root.0 + accepted.0, root.1 + accepted.1);
        (m.x, m.y) = at;
        self.stops_at_the_shop(m);
        if (m.x, m.y) == at && accepted.dot(dir) > SEAM {
            let moved = Posed::of(self, m, pose, spare);
            // Fitting near a wall can also turn a part. Check the fitted result as well as the root sweep.
            if self.room_fits_crowd(m, moved.stand.center, &moved.parts)
                && obstructions.iter().all(|(peer, k, trial)| {
                    let before = trial.map_or_else(|| fitted[*k].as_ref().unwrap(), |p| &p.before);
                    let other = trial.map_or(before, |p| &p.posed.stand);
                    !presses_further(&old.stand, &moved.stand, before, other, by, |z| self.crowd_clear(m, peer, z))
                })
            { return (Some(moved), block); }
        }
        (m.x, m.y) = (root.0, root.1);
        (None, block)
    }
}

/// Falling short at a different obstacle cannot pay for motion farther down this contact.
fn reaches_shifted_peer(block: Block, by: V, yielded: &[Yielded]) -> bool {
    yielded.iter().find(|p| p.k == block.k).is_some_and(|p| (by - p.by).dot(block.n) + 2. * SEAM >= block.gap)
}

fn presses_further(was: &Standing, now: &Standing, prior: &Standing, other: &Standing, by: V, clear: impl Fn(f32) -> bool) -> bool {
    if !now.neighbors(other, other.center - now.center) { return false; }
    now.parts.iter().zip(&was.parts).any(|(b, a)| {
        b.as_ref().is_some_and(|b| other.parts.iter().enumerate().any(|(i, c)| {
            let Some(c) = c else { return false; };
            turn_overlap(b, c, by, 0.).is_some_and(|new| {
                new.deep > SEAM && a.as_ref().zip(prior.parts.get(i).and_then(Option::as_ref))
                    .and_then(|(a, before)| turn_overlap(a, before, by, 0.)).is_none_or(|old| new.deep > old.deep + SEAM)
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
    fn only_a_driven_fitted_contact_passes_pressure_onward() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.floor.things.clear();
        for x in [9.85, 10.5, 11.0] { world.lab_guard(x, 8.25, false); }
        for m in &mut world.mobs { m.face = 0.; m.mode = crate::state::Mode::Idle; m.since = 1.; }
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let dir = V(1., 0., 0.);
        let far = crate::tuning::crowd::SEPARATE;
        let mut rig = world.mobs[0].clone();
        let body = world.mobs[1].clone();
        let mut tail = world.mobs[2].clone();
        let old_body = Posed::of(&world, &body, &mut pose, &mut spare);
        let step = Step::of(1, &body);
        // Keep the witness outside the starting pose but inside a short, real fitted sweep.
        let found = (1050..1210).rev().any(|k| {
            tail.x = body.x + k as f32 * 0.0005;
            tail.px = tail.x;
            let mut probe = body.clone();
            let (_, hit) = world.standing_slide(&mut probe, &old_body, dir, 0.004, step.radius,
                std::iter::once((2, &tail)), true, &[], &mut [None, None, None], &mut pose, &mut spare);
            hit.is_some_and(|b| b.at > 0.12 && b.at < 0.65 && b.n.dot(dir) >= SAME_FACE)
        });
        assert!(found, "a standing guard within the swept clearance");
        let f = rig.figure();
        let frame = gem_matter::bones::frame(f);
        let part = frame.bones.iter().find(|p| p.on.is_some() && !p.leg).unwrap().lead as usize;
        let bone = frame.of[part] as usize;
        rig.stand_in(&world, 1., &mut pose, &mut spare);
        let mut l = crate::tumble::Limp::of(f, &rig.body, &pose, V::default()).unwrap();
        for b in &mut l.limbs { if b.on == Some(bone as u8) { b.on = None; } }
        l.limbs[bone].on = None;
        l.limbs[bone].mass *= 24.;
        rig.limp = Some(Box::new(l));
        let p = Posed::of(&world, &rig, &mut pose, &mut spare);
        let a = p.stand.parts[part].as_ref().unwrap();
        let b = old_body.stand.parts[part].as_ref().unwrap();
        let at = b.at - dir * (a.width(dir) + b.width(dir) - 2. * super::super::TURN_STEP);
        rig.limp.as_mut().unwrap().limbs[bone].at = rig.limp.as_ref().unwrap().limbs[bone].at + at - a.at;
        let mut shifted = vec![];
        for (drive, pinned, distant) in [(true, false, false), (false, false, false), (true, true, false), (true, false, true)] {
            let (mut rig, mut body, mut tail) = (rig.clone(), body.clone(), tail.clone());
            if distant { tail.x += 0.3; }
            if pinned { tail.stuck = DT; }
            let mut p = Posed::of(&world, &rig, &mut pose, &mut spare);
            let mut q = Posed::of(&world, &body, &mut pose, &mut spare);
            let ab = |m: &Mob| (m.mode, m.hp, m.figure(), m.slips, m.flung, m.vz, m.px, m.py);
            let modes = (ab(&rig), ab(&body), ab(&tail));
            let (r, s) = (p.stand.parts[part].as_ref().unwrap(), q.stand.parts[part].as_ref().unwrap());
            let contact = super::super::pressed_plane(r, s, dir).expect("a fitted joint actually presses toward the standing guard");
            let (contact, local) = pressure_anchors(r, s, contact);
            let mut yielded = vec![];
            assert!(world.crowd_mixed(&mut rig, &mut body, &mut p, &mut q, &step, 0, drive, part, part, dir,
                contact.deep.smaller(2. * super::super::TURN_STEP + SEAM), local[0], std::iter::once((2, &tail)), &[far; 3], &mut yielded, &mut [None, None, None], &mut pose, &mut spare));
            shifted.push(body.x);
            if drive && !pinned && !distant {
                let [moved] = yielded.as_slice() else { panic!("exactly one guard ahead yields"); };
                assert_eq!(moved.k, 2);
                assert!(moved.body.x > tail.x + SEAM);
                assert_eq!(ab(&moved.body), ab(&tail));
                assert!(!presses_further(&old_body.stand, &q.stand, &moved.before, &moved.posed.stand, dir, |_| true));
            } else {
                assert!(yielded.is_empty(), "idle, pinned and distant contacts cannot forward the displacement");
            }
            assert_eq!(modes, (ab(&rig), ab(&body), ab(&tail)));
            assert!(body.limp.is_none());
        }
        assert!(shifted[0] > shifted[1] + SEAM && shifted[0] > shifted[2] + SEAM, "{shifted:?}");
        assert!(shifted[3] + SEAM >= shifted[0], "{shifted:?}");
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
                && presses_further(&before.stand, &beyond, &other, &other, by, |_| true)).then_some(other)
        }).expect("a guard whose fitted parts block the proposed slide");
        let r = Step::of(0, &m).radius;
        let mut free = m.clone();
        world.standing_slide(&mut free, &before, dir, far, r, std::iter::empty(), false, &[], &mut [], &mut pose, &mut spare).0.expect("an open slide");
        world.standing_slide(&mut m, &before, dir, far, r, std::iter::once((0, &blocker)), false, &[], &mut [None], &mut pose, &mut spare);
        assert!(m.x + SEAM < free.x, "blocked {}, free {}", m.x, free.x);
        let new = Standing::of(&world, &m, &mut pose, &mut spare);
        assert!(!presses_further(&before.stand, &new, &at, &at, by, |_| true), "the relocated guard may not enter the resting one");
    }
}
