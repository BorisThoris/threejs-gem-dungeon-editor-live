//! A loaded joint can press against a body that still stands on its feet.

use super::{Posed, Step, can_bear_pressure, nearby, pressure_anchors, takes_room, turn_overlap, turn_reach};
use super::super::{Standing, refit::{crossing_paths, refit_paths}};
use crate::state::{Mob, World};
use crate::tumble::LimbStop;
use crate::tuning::{DT, crowd::{CHAIN_PASSES, PRESS_FACES, SEAM, TURN_NEAR}, falls::{FALLS, SETTLES}};
use crate::wall_pose::Room;
use gem_matter::same::{Alike, Same};
use gem_matter::{Part, V, plan};

#[path = "crowd_relay.rs"]
mod relay;

/// An onward root move that can be installed only if the initiating contact also fits.
pub(super) struct Yielded { pub(super) k: usize, pub(super) posed: Posed, before: Standing, body: Mob }
#[derive(Clone, Copy)]
struct Block { k: usize, id: u32, at: f32, gap: f32, slope: f32, n: V, parts: [usize; 2] }
#[derive(Default)]
struct Path { available: f32, along: f32, blocks: Vec<Block> }

/// The few trials that can make room during one driven face correction.
struct Pressure<'a> {
    scene: Vec<(usize, &'a Mob)>,
    left: &'a [f32],
    attempts: usize,
    ancestors: Vec<usize>,
}

impl Pressure<'_> {
    fn receiver(&self, b: &Block, upstream: &Mob, yielded: &[Yielded]) -> Option<&Mob> {
        let (_, peer) = self.scene.iter().find(|(k, _)| *k == b.k)?;
        (super::stands_for_pressure(peer) && peer.limp.is_none()
            && V(peer.x - upstream.x, peer.y - upstream.y, 0.).dot(b.n) > SEAM
            && !self.ancestors.contains(&b.k) && !yielded.iter().any(|p| p.k == b.k)).then_some(*peer)
    }
}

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
            let (advance, path) = self.standing_slide(upright, q, dir, far, step.radius, peers.clone(), driven, &[], fitted, pose, spare);
            if path.blocks.is_empty() { advance }
            else {
                let mut original = upright.clone();
                (original.x, original.y) = root;
                let mut scene = vec![(step.k, &original), (source, &*rig)];
                for (k, peer) in peers.clone() { scene.push((k, peer)); }
                let mut drive = Pressure { scene, left, attempts: CHAIN_PASSES * PRESS_FACES, ancestors: vec![step.k] };
                let coupled = if path.blocks.len() > 1 {
                    let clear = V(upright.x - root.0, upright.y - root.1, 0.).dot(dir);
                    self.coupled_pressure(&drive, step.k, Some(source), q, dir, &path, clear, yielded, fitted, pose, spare)
                } else { None };
                if let Some((head, moved)) = coupled {
                    (upright.x, upright.y) = head;
                    Some(moved)
                } else {
                    self.opens_pressure(&mut drive, &original, upright, q, step.k, Some(source), dir, far, step.radius,
                        advance, &path, CHAIN_PASSES, yielded, fitted, pose, spare)
                }
            }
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
        let fits = solved && self.room_fits_crowd(rig, p.stand.center, pose)
            && self.refits_room(rig, p, p.stand.center, pose, V::default());
        let clears = fits && {
            let mut end = p.stand.clone();
            end.set_pose(pose);
            let upper = moved.as_ref().map_or(&q.stand, |next| &next.stand);
            // The gravity pass owns a body resting on the fitted surface beneath it.
            let bearing = self.floor.tall && upright.z > rig.z && upright.vz == 0. && !rig.falling() && !rig.flies() && {
                let ground = self.floor.bears(upright.x, upright.y, upright.z);
                let reach = (FALLS * DT * DT + SETTLES).smaller(upright.z - ground);
                upright.z > ground && upper.settles_on(&end, SETTLES, reach)
            };
            (bearing || !crossing_paths(&p.stand, &end, &q.stand, upper))
                && yielded.iter().all(|next| {
                    !crossing_paths(&p.stand, &end, &next.before, &next.posed.stand)
                        && !presses_further(&p.stand, &end, &next.before, &next.posed.stand, n,
                            |z| self.crowd_clear(rig, &next.body, z))
                })
        };
        if clears {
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

    /// Share the initiating effort between the parent and all reached contact normals.
    fn pressure_travel(&self, drive: &Pressure<'_>, upstream: &Mob, path: &Path, yielded: &[Yielded]) -> f32 {
        let weight = self.crowd_weight(upstream);
        if weight <= 0. { return 0.; }
        let mut high = path.available;
        let mut effort = high / weight;
        let mut resistance = 1. / weight;
        for b in &path.blocks {
            if high * b.slope <= b.gap + SEAM { continue; }
            let mobility = drive.receiver(b, upstream, yielded).map_or(0., |peer| self.crowd_weight(peer));
            if mobility <= 0. || drive.left[b.k] <= SEAM { return high.smaller(b.gap / b.slope); }
            high = high.smaller((b.gap + drive.left[b.k]) / b.slope);
            // Along the parent path, a child contributes the normal reaction projected back onto that path.
            effort += b.gap * b.slope / mobility;
            resistance += b.slope * b.slope / mobility;
            high = high.smaller(effort / resistance);
        }
        high
    }

    /// Try the leaves first. If the actual fitted sweep falls short, recompute every branch at the shorter reach.
    fn opens_pressure(&self, drive: &mut Pressure<'_>, original: &Mob, m: &mut Mob, old: &Posed, k: usize, omit: Option<usize>, dir: V, far: f32, radius: f32, advance: Option<Posed>, path: &Path, hops: usize, yielded: &mut Vec<Yielded>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Option<Posed> {
        if hops == 0 || path.blocks.is_empty() { return advance; }
        let clipped = (m.x, m.y);
        let settled = V(m.x - original.x, m.y - original.y, 0.).dot(dir);
        let mut wanted = self.pressure_travel(drive, original, path, yielded);
        let start = yielded.len();
        for _ in 0..CHAIN_PASSES {
            if wanted <= settled + SEAM { break; }
            for b in &path.blocks {
                let needed = wanted * b.slope - b.gap;
                if needed <= SEAM { continue; }
                if drive.attempts == 0 { break; }
                if drive.receiver(b, original, yielded).is_none() { continue; }
                drive.attempts -= 1;
                self.moves_tail(drive, *b, needed, hops - 1, yielded, fitted, pose, spare);
            }
            if yielded.len() == start { break; }
            (m.x, m.y) = (original.x, original.y);
            let budget = far * wanted / path.along;
            let peers = drive.scene.iter().copied().filter(|(peer, _)| *peer != k && Some(*peer) != omit);
            let (trial, _) = self.standing_slide(m, old, dir, budget, radius, peers, false, yielded, fitted, pose, spare);
            let reached = V(m.x - original.x, m.y - original.y, 0.).dot(dir);
            if let Some(trial) = trial
                && reached > settled + SEAM
                && path.blocks.iter().all(|b| yielded[start..].iter().find(|p| p.k == b.k)
                    .is_none_or(|p| reaches_shifted_peer(*b, &old.stand, &trial.stand, p)))
                && yielded[start..].iter().enumerate().all(|(i, a)| {
                    !crossing_paths(&old.stand, &trial.stand, &a.before, &a.posed.stand)
                        && yielded[..start + i].iter().all(|b| !crossing_paths(&a.before, &a.posed.stand, &b.before, &b.posed.stand))
                })
            { return Some(trial); }
            yielded.truncate(start);
            // A second trial must do less work, even if a refit kept the same root.
            wanted = (wanted - SEAM).smaller(reached);
        }
        (m.x, m.y) = clipped;
        advance
    }

    fn moves_tail(&self, drive: &mut Pressure<'_>, b: Block, needed: f32, hops: usize, yielded: &mut Vec<Yielded>, fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        let (_, peer) = drive.scene.iter().copied().find(|(k, _)| *k == b.k).unwrap();
        let far = needed.smaller(drive.left[b.k]);
        if far <= SEAM { return; }
        let mut trial = peer.clone();
        let old = Posed::of(self, peer, pose, spare);
        let radius = Step::of(b.k, peer).radius;
        let peers = drive.scene.iter().copied().filter(|(k, _)| *k != b.k);
        let (advance, path) = self.standing_slide(&mut trial, &old, b.n, far, radius, peers, hops > 0, yielded, fitted, pose, spare);
        drive.ancestors.push(b.k);
        let accepted = self.opens_pressure(drive, peer, &mut trial, &old, b.k, None, b.n, far, radius,
            advance, &path, hops, yielded, fitted, pose, spare);
        drive.ancestors.pop();
        if let Some(posed) = accepted { yielded.push(Yielded { k: b.k, body: trial, before: old.stand, posed }); }
    }

    fn standing_slide<'a>(&self, m: &mut Mob, old: &Posed, dir: V, far: f32, radius: f32, peers: impl Iterator<Item = (usize, &'a Mob)>, discover: bool, yielded: &[Yielded], fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> (Option<Posed>, Path) {
        self.trace_standing::<true>(m, old, dir, far, radius, peers, discover, yielded, fitted, pose, spare)
    }

    fn trace_standing<'a, const FIT: bool>(&self, m: &mut Mob, old: &Posed, dir: V, far: f32, radius: f32, peers: impl Iterator<Item = (usize, &'a Mob)>, discover: bool, yielded: &[Yielded], fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> (Option<Posed>, Path) {
        let root = old.stand.center;
        self.crowd_slide(m, dir, radius, far);
        let by = V(m.x - root.0, m.y - root.1, 0.);
        let along = by.dot(dir);
        if along <= SEAM { (m.x, m.y) = (root.0, root.1); return (None, Path::default()); }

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
        if fraction * along <= SEAM { (m.x, m.y) = (root.0, root.1); return (None, Path::default()); }
        let room_fraction = fraction;
        let mut path = Path { available: fraction * along, along, blocks: vec![] };
        let near = turn_reach(m) + by.len();
        let mut obstructions = vec![];
        for (k, peer) in peers {
            if !discover && fraction * along <= SEAM { break; }
            let moved = yielded.iter().find(|p| p.k == k);
            let peer = moved.map_or(peer, |p| &p.body);
            if !takes_room(peer) || !nearby(m, peer, near + turn_reach(peer)) { continue; }
            let other = match moved {
                Some(p) => &p.posed.stand,
                None => fitted[k].get_or_insert_with(|| Standing::of(self, peer, pose, spare)),
            };
            if FIT { obstructions.push((peer, k, moved)); }
            let gap = other.center - root;
            let between = |gap: f32, by: f32| gap.clamp(0f32.smaller(by), 0f32.larger(by));
            let near = gap - V(between(gap.0, by.0), between(gap.1, by.1), 0.);
            if !old.stand.neighbors(other, near) { continue; }
            if let Some((parts, met)) = old.stand.part_meeting(other, m, peer, travel, true, self.floor.tall, rise)
                && self.crowd_clear(m, peer, met.at.2)
            {
                fraction = fraction.smaller((met.time - SEAM / by.len()).larger(0.));
                if discover && met.time < room_fraction {
                    let closing = by.dot(met.n);
                    let block = Block { k, id: peer.id, at: met.time, gap: met.time * closing, slope: closing / along, n: met.n, parts };
                    let at = path.blocks.partition_point(|b| b.at.against(&block.at).then_with(|| b.id.cmp(&block.id)).is_le());
                    if at < PRESS_FACES {
                        if path.blocks.len() == PRESS_FACES { path.blocks.pop(); }
                        path.blocks.insert(at, block);
                    }
                }
            }
        }
        if !FIT { return (None, path); }
        let accepted = by * fraction;
        let at = (root.0 + accepted.0, root.1 + accepted.1);
        (m.x, m.y) = at;
        self.stops_at_the_shop(m);
        if (m.x, m.y) == at && accepted.dot(dir) > SEAM {
            let moved = Posed::of(self, m, pose, spare);
            // The root sweep used the original pose. A new fit can give a limb a path of its own.
            let turns = refit_paths(&old.stand, &moved.stand);
            if self.room_fits_crowd(m, moved.stand.center, &moved.parts)
                && self.refits_room(m, old, moved.stand.center, &moved.parts, travel * fraction)
                && obstructions.iter().all(|(peer, k, trial)| {
                    let before = trial.map_or_else(|| fitted[*k].as_ref().unwrap(), |p| &p.before);
                    let other = trial.map_or(before, |p| &p.posed.stand);
                    !(trial.is_none() && turns.iter().any(|path| path.crosses_fixed(other)))
                        && !presses_further(&old.stand, &moved.stand, before, other, by, |z| self.crowd_clear(m, peer, z))
                })
            { return (Some(moved), path); }
        }
        (m.x, m.y) = (root.0, root.1);
        (None, path)
    }

    fn refits_room(&self, m: &Mob, old: &Posed, center: V, pose: &[Part], by: V) -> bool {
        let f = m.figure();
        let base = V(0., 0., old.stand.center.2);
        let rise = V(0., 0., center.2);
        if old.parts.iter().zip(pose).all(|(a, b)| a.turn == b.turn && (b.at + rise - a.at - base - by).len() <= SEAM) { return true; }
        let (wide, tall) = plan(f).size;
        let middle = old.stand.center.lerp(center, 0.5) + V(0., 0., m.h + tall * 0.5);
        let reach = wide.larger(tall) + m.h + TURN_NEAR + (center - old.stand.center).len();
        if !Room::may_meet(&self.floor, middle, reach) { return true; }
        let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, middle, reach);
        room.refit_room(f, &m.body, &old.parts, pose, base, rise, by)
    }
}

/// Falling short at a different obstacle cannot pay for motion farther down this contact.
fn reaches_shifted_peer(block: Block, before: &Standing, after: &Standing, peer: &Yielded) -> bool {
    let n = block.n;
    let [a, b] = block.parts;
    let (Some(a0), Some(a1), Some(b0), Some(b1)) = (
        before.parts.get(a).and_then(Option::as_ref), after.parts.get(a).and_then(Option::as_ref),
        peer.before.parts.get(b).and_then(Option::as_ref), peer.posed.stand.parts.get(b).and_then(Option::as_ref),
    ) else { return false; };
    let front = (a1.at - a0.at).dot(n) + a1.width(n) - a0.width(n);
    let back = (b1.at - b0.at).dot(n) + b0.width(n) - b1.width(n);
    back > SEAM && front - back + 2. * SEAM >= block.gap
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
    use crate::tuning::crowd::SAME_FACE;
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
            hit.blocks.first().is_some_and(|b| b.at > 0.12 && b.at < 0.65 && b.n.dot(dir) >= SAME_FACE)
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
    fn two_reached_fitted_faces_share_one_shove() {
        let mut world = World::lab(5);
        world.mobs.clear();
        world.floor.things.clear();
        world.lab_guard(10.5, 8.25, true);
        world.lab_beast(crate::map::MobKind::Rat, 11., 8.);
        world.lab_beast(crate::map::MobKind::Rat, 11., 8.5);
        for m in &mut world.mobs { m.face = 0.; m.mode = crate::state::Mode::Idle; m.since = 1.; }
        let root = world.mobs[0].clone();
        let mut peers = [world.mobs[1].clone(), world.mobs[2].clone()];
        let (mut pose, mut spare) = (vec![], [vec![], vec![]]);
        let old = Posed::of(&world, &root, &mut pose, &mut spare);
        let step = Step::of(0, &root);
        let dir = V(1., 0., 0.);
        let far = 0.012;

        let mut onset = None::<f32>;
        for (i, peer) in peers.iter_mut().enumerate() {
            let sign = if i == 0 { -1. } else { 1. };
            let found = [0., sign * 0.58, -sign * 0.58, sign * std::f32::consts::FRAC_PI_2].into_iter().any(|face| {
                peer.face = face;
                [0.26, 0.32, 0.38, 0.44, 0.50, 0.56].into_iter().any(|side| (220..2000).rev().any(|x| {
                    (peer.x, peer.y) = (root.x + x as f32 * 0.0005, root.y + side * sign);
                    (peer.px, peer.py) = (peer.x, peer.y);
                    let mut probe = root.clone();
                    let (_, path) = world.standing_slide(&mut probe, &old, dir, far, step.radius, std::iter::once((i + 1, &*peer)),
                        true, &[], &mut [None, None, None], &mut pose, &mut spare);
                    path.blocks.first().is_some_and(|b| {
                        let head_on = b.n.dot(dir);
                        if b.at < 0.14 || b.at > 0.40 || head_on <= 0.5 { return false; }
                        if (i == 0 && head_on >= SAME_FACE) || onset.is_some_and(|at| (b.at - at).abs() > 0.05) { return false; }
                        // A face can close while another part of the same creature blocks its outward path.
                        let from = Posed::of(&world, peer, &mut pose, &mut spare);
                        let mut out = peer.clone();
                        let radius = Step::of(i + 1, peer).radius;
                        let test_travel = (1. - b.at) * far * head_on;
                        let (clear, _) = world.standing_slide(&mut out, &from, b.n, test_travel, radius,
                            std::iter::once((0, &root)), false, &[], &mut [None, None, None], &mut pose, &mut spare);
                        if clear.is_none() || V(out.x - peer.x, out.y - peer.y, 0.).dot(b.n) < test_travel - SEAM { return false; }
                        if i == 0 { onset = Some(b.at); }
                        true
                    })
                }))
            });
            assert!(found, "branch {i} has its own real swept contact within the same root path");
        }
        let mut previous = None;
        for (reverse, pin) in [(false, None), (true, None), (false, Some(0)), (true, Some(0)), (false, Some(1))] {
            let mut peers = peers.clone();
            let order = if reverse { [1, 0] } else { [0, 1] };
            let measure = |m: &mut Mob, peers: &[Mob; 2], fitted: &mut [Option<Standing>], pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]| {
                world.standing_slide(m, &old, dir, far, step.radius, order.into_iter().map(|i| (i + 1, &peers[i])),
                    true, &[], fitted, pose, spare)
            };
            let mut head = root.clone();
            let mut fitted = [None, None, None];
            let (mut clipped, mut path) = measure(&mut head, &peers, &mut fitted, &mut pose, &mut spare);
            assert_eq!(path.blocks.len(), 2);
            let held = pin.map(|i| path.blocks[i].k);
            if let Some(k) = held {
                peers[k - 1].stuck = DT;
                if pin == Some(1) {
                    // There is space for the nearer branch to yield before reaching the fixed one.
                    peers[k - 1].x += 0.003;
                    peers[k - 1].px = peers[k - 1].x;
                    head.x = root.x;
                    fitted[k] = None;
                    (clipped, path) = measure(&mut head, &peers, &mut fitted, &mut pose, &mut spare);
                    assert_eq!(path.blocks[1].k, k);
                }
            }
            let clear_without_relay = head.x;
            let mut drive = Pressure { scene: vec![(0, &root), (1, &peers[0]), (2, &peers[1])],
                left: &[far; 3], attempts: CHAIN_PASSES * PRESS_FACES, ancestors: vec![0] };
            let mut yielded = vec![];
            let end = world.opens_pressure(&mut drive, &root, &mut head, &old, 0, None, dir, far, step.radius,
                clipped, &path, CHAIN_PASSES, &mut yielded, &mut fitted, &mut pose, &mut spare).expect("the root has some free travel");
            if pin == Some(0) {
                assert!(yielded.is_empty(), "a pinned first contact cannot move the other branch");
                assert_eq!(head.x, clear_without_relay);
                continue;
            }
            assert!(head.x > clear_without_relay + SEAM, "pin {pin:?}, yielded {}, reached {}", yielded.len(), head.x - root.x);
            assert_eq!(yielded.len(), if pin.is_none() { 2 } else { 1 },
                "pin {pin:?}, {}, reached {}", path.blocks.iter().map(|b| format!("{} at {} along {:?}", b.k, b.at, b.n)).collect::<Vec<_>>().join(", "), head.x - root.x);
            let mut by = [V::default(); 2];
            for next in &yielded {
                let from = &peers[next.k - 1];
                let block = path.blocks.iter().find(|b| b.k == next.k).unwrap();
                by[next.k - 1] = V(next.body.x - from.x, next.body.y - from.y, 0.);
                let traveled = by[next.k - 1];
                assert_ne!(Some(next.k), held);
                assert!(traveled.dot(block.n) > SEAM);
                assert!((traveled - block.n * traveled.dot(block.n)).len() < SEAM);
                assert!(reaches_shifted_peer(*block, &old.stand, &end.stand, next));
                assert!(!presses_further(&old.stand, &end.stand, &next.before, &next.posed.stand, dir, |_| true));
            }
            if pin.is_none() {
                if let Some((x, was)) = previous { assert_eq!((x, was), (head.x, by)); }
                previous = Some((head.x, by));
            }
        }
    }

    #[test]
    fn two_clear_endpoints_do_not_allow_parts_to_cross_in_transit() {
        let at = |p| Standing { parts: vec![Some(Volume::new(Part { at: p, turn: R::ID }, V::default(), V(0.004, 0.004, 0.004)))],
            center: p, reach: (0.004, 0.004) };
        let a = at(V(-0.02, 0., 0.6));
        let next_a = at(V(0.02, 0., 0.6));
        let b = at(V(0., -0.02, 0.6));
        let next_b = at(V(0., 0.02, 0.6));
        assert!(!crossing_paths(&a, &next_a, &b, &b));
        assert!(!crossing_paths(&next_a, &next_a, &b, &next_b));
        assert!(crossing_paths(&a, &next_a, &b, &next_b));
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
