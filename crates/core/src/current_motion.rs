//! Share a quiet current's remaining travel with the first body it meets.

use crate::crowd::{CurrentHit, CurrentPeers, CurrentPose};
use crate::state::{Mob, World};
use crate::tuning::{crowd::{RADIUS, SEAM, TURN_NEAR}, wall_pose::FITS};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, plan};

fn reach(m: &Mob) -> f32 {
    let (width, height) = plan(m.figure()).size;
    let shield = if m.shield.is_some() { gem_matter::shields::RADIUS } else { 0. };
    width.larger(height) + shield + TURN_NEAR
}

fn close(a: &Mob, b: &Mob, travel: f32) -> bool {
    a.limp.is_some() || b.limp.is_some() || (a.x - b.x).hypotenuse(a.y - b.y) <= reach(a) + reach(b) + travel
}

fn fraction(hit: CurrentHit, by: V) -> f32 {
    (hit.time - SEAM / by.dot(hit.n).larger(SEAM)).clamp(0., 1.)
}

impl World {
    /// Resolve the water's quiet displacement after the ordinary movement and impact pass.
    pub(crate) fn current_moves(&mut self, mobs: &mut [Mob], wants: &mut [V]) {
        let mut order: Vec<_> = (0..mobs.len()).filter(|&k| wants[k].len() > SEAM).collect();
        // A body further downstream has already made its own room when another follows.
        let along = |k: usize| V(mobs[k].x, mobs[k].y, 0.).dot(wants[k].norm());
        order.sort_by(|&a, &b| along(b).against(&along(a)).then_with(|| mobs[a].id.cmp(&mobs[b].id)));
        for k in order {
            let by = std::mem::take(&mut wants[k]);
            if by.len() <= SEAM { continue; }
            let source = &mobs[k];
            let trial = self.current_trial(source, by, 0.25, false);
            let advance = self.current_change(source, &trial);
            if advance.len() <= SEAM { continue; }
            let peers = CurrentPeers::new(self, mobs.iter().enumerate().filter(|(i, m)| *i != k && close(source, m, advance.len() * 2.)));
            if peers.is_empty() { self.notes_current_move(source, &trial, None); mobs[k] = trial; continue; }
            let before = CurrentPose::at(self, source);
            let hit = peers.first_hit(&before, advance);
            if let Some(hit) = hit {
                let other = &mobs[hit.k];
                if let Some((driver, receiver)) = self.current_gives(source, other, &before, advance, hit, &peers, mobs) {
                    let gave = self.current_change(other, &receiver);
                    // A body carried part of its own intended distance has only the rest left to travel.
                    let left = wants[hit.k];
                    let dir = left.norm();
                    wants[hit.k] = left - dir * gave.dot(dir).clamp(0., left.len());
                    self.notes_current_move(source, &driver, Some((other, &receiver)));
                    mobs[k] = driver;
                    mobs[hit.k] = receiver;
                    continue;
                }
            } else if peers.permits(&before, &CurrentPose::at(self, &trial), None) {
                self.notes_current_move(source, &trial, None);
                mobs[k] = trial;
                continue;
            }
            if let Some(limited) = self.current_limited(source, &before, &peers, advance, 0.25, false, hit) {
                self.notes_current_move(source, &limited, None);
                mobs[k] = limited;
            }
        }
    }

    fn current_trial(&self, m: &Mob, by: V, radius: f32, careful: bool) -> Mob {
        let mut trial = m.clone();
        self.slide_mob_body(&mut trial, by.0, by.1, radius, careful);
        trial
    }

    fn current_change(&self, from: &Mob, to: &Mob) -> V {
        let z = if self.floor.tall { to.z - from.z } else { self.floor.ground_at(to.x, to.y) - self.floor.ground_at(from.x, from.y) };
        V(to.x - from.x, to.y - from.y, z)
    }

    fn current_limited(&self, m: &Mob, from: &CurrentPose, peers: &CurrentPeers, by: V, radius: f32, careful: bool, hit: Option<CurrentHit>) -> Option<Mob> {
        let mut by = by * hit.map_or(1., |h| fraction(h, by));
        for _ in 0..=FITS {
            if by.len() <= SEAM { return None; }
            let trial = self.current_trial(m, by, radius, careful);
            let moved = self.current_change(m, &trial);
            if moved.len() <= SEAM { return None; }
            if peers.first_hit(from, moved).is_none() && peers.permits(from, &CurrentPose::at(self, &trial), None) { return Some(trial); }
            by = by * 0.5;
        }
        None
    }

    fn current_gives(&self, source: &Mob, other: &Mob, from: &CurrentPose, by: V, hit: CurrentHit, peers: &CurrentPeers, mobs: &[Mob]) -> Option<(Mob, Mob)> {
        let mobility = self.crowd_weight(other);
        if mobility <= 0. { return None; }
        let n = V(hit.n.0, hit.n.1, 0.).norm();
        let closing = by.dot(n);
        if closing <= SEAM { return None; }
        let into = closing * (1. - hit.time);
        let weight = self.crowd_weight(source);
        let push = n * (into * mobility / (weight + mobility));
        let radius = (plan(other.figure()).size.0 * 0.5).clamp(RADIUS.0, RADIUS.1);
        let peer_from = CurrentPose::at(self, other);
        // The receiving body can reach someone outside the driver's contact bounds.
        let others = CurrentPeers::new(self, mobs.iter().enumerate().filter(|(_, m)| m.id != source.id && m.id != other.id && close(other, m, push.len())));
        let receiver = self.current_limited(other, &peer_from, &others, push, radius, true, others.first_hit(&peer_from, push))?;
        let gave = self.current_change(other, &receiver).dot(n);
        if gave <= SEAM { return None; }
        let reach = (hit.time + (gave - SEAM) / closing).clamp(0., 1.);
        let driver = self.current_trial(source, by * reach, 0.25, false);
        let end = CurrentPose::at(self, &driver);
        // The driver must reach the face it is asking the receiver to move.
        let reached = self.current_change(source, &driver).dot(n);
        if reached + 2. * SEAM < closing * hit.time + gave
            || !peers.permits(from, &end, Some(hit.k))
            || !peers.pair_permits(from, &end, hit.k, &CurrentPose::at(self, &receiver))
        { return None; }
        Some((driver, receiver))
    }
}
