//! Launched bodies share the time left in the step, including after an impact.

use crate::crowd::{CurrentPose, CurrentSweep};
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, crowd::SEAM, kick::{FLIGHT_EVENTS, FLIGHT_SPLIT, FORCED_RADIUS, SLOWS, STOPS}};
use gem_matter::same::{Alike, Same};
use crate::wall_pose::BodyContact;
use gem_matter::V;

struct RoomStop { who: usize, time: f32, face: V, met: Option<BodyContact> }
struct Pair { who: [usize; 2], before: [usize; 2] }
struct PeerStop { who: [usize; 2], hit: CurrentSweep, time: f32, safe: f32 }

fn velocity(m: &Mob) -> V { V(m.flung.0, m.flung.1, 0.) }
fn moving(m: &Mob) -> bool { m.flung != (0., 0.) && m.mode != Mode::Dead && !m.gone && !m.rooted() }

impl World {
    /// How fast it gets anywhere: what it has sunk in holds on to it.
    fn waded(&self, m: &Mob) -> V { velocity(m) * self.mire_slows(m) }

    /// A step is divided at the first contact, then the new velocities spend what is left.
    pub(crate) fn flung_step(&mut self, mobs: &mut [Mob]) {
        if !mobs.iter().any(|m| m.flung != (0., 0.)) { return; }
        self.starts_flight_draw();
        let mut order: Vec<_> = (0..mobs.len()).collect();
        order.sort_by_key(|&i| mobs[i].id);
        let mut left = DT;
        for _ in 0..FLIGHT_EVENTS {
            for m in mobs.iter_mut().filter(|m| m.flung != (0., 0.) && !moving(m)) { m.flung = (0., 0.); }
            let fliers: Vec<_> = order.iter().copied().filter(|&i| moving(&mobs[i])).collect();
            if fliers.is_empty() || left <= f32::EPSILON { break; }
            let wall = fliers.iter().filter_map(|&i| self.flung_room(mobs, i, left))
                .min_by(|a, b| a.time.against(&b.time).then_with(|| mobs[a.who].id.cmp(&mobs[b.who].id)));
            let horizon = wall.as_ref().map_or(left, |hit| hit.time);
            let motion: Vec<_> = mobs.iter().map(|m| if moving(m) { self.flung_change(m, horizon) } else { V::default() }).collect();
            let (pairs, poses) = self.flung_pairs(mobs, &order, &motion);
            let peer = first_peer(&pairs, &poses, &motion, horizon);
            let elapsed = peer.as_ref().map_or(horizon, |hit| hit.time);
            let safe = peer.as_ref().map_or(horizon, |hit| hit.safe);
            let went = self.move_fliers(mobs, &fliers, &pairs, &poses, safe, left);
            if went < safe {
                // A changing fit held a part sooner than the straight sweep could say.
                if went <= f32::EPSILON { return; }
                self.slow_fliers(mobs, &fliers, went);
                left -= went;
                continue;
            }
            self.slow_fliers(mobs, &fliers, elapsed);
            left -= elapsed;
            let at = (DT - left) / DT;
            if let Some(hit) = peer {
                let [i, j] = hit.who;
                for k in [i, j] { self.holds_flight_pose(&mobs[k], at); }
                self.hits_flung_peer(mobs, i, j, hit.hit.faces, self.waded(&mobs[i]));
                // The impact changes the fit at this time. No path is swept across that change.
                for k in [i, j] { self.notes_flight_move(&mobs[k], &mobs[k], at, at); }
            } else if let Some(hit) = wall {
                self.holds_flight_pose(&mobs[hit.who], at);
                self.flung_wall(&mut mobs[hit.who], hit.face, hit.met);
                self.notes_flight_move(&mobs[hit.who], &mobs[hit.who], at, at);
            } else {
                break;
            }
            self.forced_room_changed();
        }
        // If a pile still has work left, keep the last proven set of poses for this step.
    }

    fn flung_change(&self, m: &Mob, time: f32) -> V {
        let V(x, y, _) = self.waded(m) * time;
        let rise = if self.floor.tall { 0. } else { self.floor.ground_at(m.x + x, m.y + y) - self.floor.ground_at(m.x, m.y) };
        V(x, y, rise)
    }

    fn flung_room(&self, mobs: &[Mob], i: usize, left: f32) -> Option<RoomStop> {
        let m = &mobs[i];
        let v = self.waded(m);
        let mut to = m.clone();
        let along = v * left;
        let (blocked, mut met) = self.slide_mob_contact(&mut to, along.0, along.1, FORCED_RADIUS, false);
        if !blocked { return None; }
        let face = (along - V(to.x - m.x, to.y - m.y, 0.)).norm();
        let (mut lo, mut hi) = (0., left);
        for _ in 0..FLIGHT_SPLIT {
            let half = (lo + hi) * 0.5;
            let by = v * half;
            let mut probe = m.clone();
            let (blocked, first) = self.slide_mob_contact(&mut probe, by.0, by.1, FORCED_RADIUS, false);
            if blocked { (hi, met) = (half, first); } else { lo = half; }
        }
        // The rejected part of a diagonal move also contains travel along the wall.
        let normal = |h: BodyContact| -V(h.normal.0, h.normal.1, 0.).norm();
        let met = met.filter(|&h| v.dot(normal(h)) > SEAM);
        let face = met.map_or_else(|| if face.len() > SEAM { face } else { v.norm() }, normal);
        Some(RoomStop { who: i, time: lo, face, met })
    }

    fn flung_pairs(&self, mobs: &[Mob], order: &[usize], motion: &[V]) -> (Vec<Pair>, Vec<CurrentPose>) {
        let mut known = vec![None; mobs.len()];
        let mut poses = Vec::new();
        let mut pairs = Vec::new();
        for &i in order.iter().filter(|&&i| motion[i] != V::default()) {
            for &j in order {
                let peer = &mobs[j];
                if i == j || !peer.fightable() || peer.mode == Mode::Away
                    || motion[j] != V::default() && mobs[i].fightable() && mobs[i].mode != Mode::Away && peer.id < mobs[i].id
                    || !crate::current_motion::close(&mobs[i], peer, motion[i].len() + motion[j].len()) { continue; }
                let before = [i, j].map(|k| *known[k].get_or_insert_with(|| {
                    poses.push(CurrentPose::at(self, &mobs[k]));
                    poses.len() - 1
                }));
                pairs.push(Pair { who: [i, j], before });
            }
        }
        (pairs, poses)
    }

    fn move_fliers(&mut self, mobs: &mut [Mob], fliers: &[usize], pairs: &[Pair], poses: &[CurrentPose], safe: f32, left: f32) -> f32 {
        let mut time = safe;
        let mut after = Vec::new();
        for _ in 0..=crate::tuning::wall_pose::FITS {
            if time <= f32::EPSILON { return 0.; }
            let trials: Vec<_> = fliers.iter().map(|&i| {
                let mut m = mobs[i].clone();
                let by = self.waded(&m) * time;
                self.slide_mob_body(&mut m, by.0, by.1, FORCED_RADIUS, false);
                m
            }).collect();
            after.clear();
            after.resize_with(poses.len(), || None);
            let fits = pairs.iter().all(|pair| {
                for (&i, &k) in pair.who.iter().zip(&pair.before) {
                    if after[k].is_none() && let Ok(q) = fliers.binary_search_by_key(&mobs[i].id, |&j| mobs[j].id) {
                        after[k] = Some(CurrentPose::at(self, &trials[q]));
                    }
                }
                let [a, b] = pair.before;
                poses[a].permits(after[a].as_ref().unwrap_or(&poses[a]), &poses[b], after[b].as_ref().unwrap_or(&poses[b]))
            });
            if fits {
                let start = (DT - left) / DT;
                let end = (DT - (left - time)) / DT;
                for pair in pairs { for i in pair.who { self.holds_flight_pose(&mobs[i], start); } }
                for (&i, m) in fliers.iter().zip(trials) {
                    self.notes_flight_move(&mobs[i], &m, start, end);
                    mobs[i] = m;
                }
                return time;
            }
            time *= 0.5;
        }
        0.
    }

    fn slow_fliers(&self, mobs: &mut [Mob], fliers: &[usize], time: f32) {
        if time <= 0. { return; }
        for &i in fliers {
            let m = &mut mobs[i];
            if !self.mob_rests_on_room(m) { continue; }
            let v = velocity(m);
            let fast = v.len();
            let k = 1. - SLOWS * self.grips(m.x, m.y) * time / fast;
            m.flung = if fast * k < STOPS { (0., 0.) } else { (v.0 * k, v.1 * k) };
        }
    }
}

fn first_peer(pairs: &[Pair], poses: &[CurrentPose], motion: &[V], horizon: f32) -> Option<PeerStop> {
    let mut first: Option<PeerStop> = None;
    for &Pair { who: [i, j], before: [a, b] } in pairs {
        let by = motion[i] - motion[j];
        let Some(hit) = poses[a].sweep(&poses[b], by) else { continue; };
        if hit.time >= 1. { continue; }
        let time = horizon * hit.time;
        if first.as_ref().is_some_and(|earlier| earlier.time <= time) { continue; }
        let safe = horizon * (hit.time - SEAM / by.dot(hit.n).larger(SEAM)).larger(0.);
        first = Some(PeerStop { who: [i, j], hit, time, safe });
    }
    first
}
