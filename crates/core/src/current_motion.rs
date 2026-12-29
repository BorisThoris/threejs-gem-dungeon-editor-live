//! Sweep the parts of a creature driven by a current, a rune or an impact.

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

pub(crate) fn close(a: &Mob, b: &Mob, travel: f32) -> bool {
    a.limp.is_some() || b.limp.is_some() || (a.x - b.x).hypotenuse(a.y - b.y) <= reach(a) + reach(b) + travel
}

fn fraction(hit: CurrentHit, by: V) -> f32 {
    (hit.time - SEAM / by.dot(hit.n).larger(SEAM)).clamp(0., 1.)
}

struct Push { driver: Mob, peer: Option<(usize, Mob)> }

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
            let Some(Push { driver, peer }) = self.body_push(mobs, k, by, 0.25) else { continue; };
            self.notes_current_move(&mobs[k], &driver, peer.as_ref().map(|(i, to)| (&mobs[*i], to)));
            mobs[k] = driver;
            if let Some((i, receiver)) = peer {
                let gave = self.push_change(&mobs[i], &receiver);
                // A body carried part of its own intended distance has only the rest left to travel.
                let left = wants[i];
                let dir = left.norm();
                wants[i] = left - dir * gave.dot(dir).clamp(0., left.len());
                mobs[i] = receiver;
            }
        }
    }

    /// Move the struck creature and, if it makes contact, the peer that gives way.
    pub(crate) fn push_creature(&self, mobs: &mut [Mob], k: usize, by: V, radius: f32) -> bool {
        let Some(Push { driver, peer }) = self.body_push(mobs, k, by, radius) else { return false; };
        mobs[k] = driver;
        if let Some((i, receiver)) = peer { mobs[i] = receiver; }
        true
    }

    /// Spend the slow recoil once, before the limbs settle and the feet seek support again.
    pub(crate) fn recoil_mobs(&mut self, mobs: &mut [Mob]) {
        let budgets: Vec<_> = mobs.iter_mut().map(Mob::recoil_budget).collect();
        let mut wants: Vec<_> = budgets.iter().map(|b| b.as_ref().map_or(V::default(), |b| b.by)).collect();
        let mut order: Vec<_> = (0..mobs.len()).filter(|&k| budgets[k].is_some()).collect();
        let along = |k: usize| V(mobs[k].x, mobs[k].y, 0.).dot(wants[k].norm());
        order.sort_by(|&a, &b| along(b).against(&along(a)).then_with(|| mobs[a].id.cmp(&mobs[b].id)));
        for k in order {
            let budget = budgets[k].as_ref().expect("only bodies with recoil are ordered");
            let by = wants[k];
            if by.len() <= SEAM { mobs[k].finishes_recoil(budget, false); continue; }
            let mut trial = mobs[k].clone();
            let room_stop = self.slide_mob_body(&mut trial, by.0, by.1, crate::tuning::kick::FORCED_RADIUS, false);
            let advance = self.push_change(&mobs[k], &trial);
            let Some(Push { driver, peer }) = self.push_trial_through_peers(mobs, k, trial, crate::tuning::kick::FORCED_RADIUS) else {
                mobs[k].finishes_recoil(budget, true);
                continue;
            };
            let clipped = (advance - self.push_change(&mobs[k], &driver)).len() > SEAM;
            let other = peer.as_ref().map(|(i, to)| (&mobs[*i], to));
            let end = self.notes_recoil_push(mobs, k, &driver, other, advance.len() * 2.);
            mobs[k] = driver;
            if let Some((i, receiver)) = peer {
                let gave = self.push_change(&mobs[i], &receiver);
                let dir = wants[i].norm();
                wants[i] = wants[i] - dir * gave.dot(dir).clamp(0., wants[i].len());
                mobs[i] = receiver;
            }
            let was = mobs[k].act();
            mobs[k].finishes_recoil(budget, room_stop || clipped);
            if mobs[k].act() != was && let Some(at) = end { self.notes_recoil_change(&mobs[k], at); }
        }
    }

    fn body_push(&self, mobs: &[Mob], k: usize, by: V, radius: f32) -> Option<Push> {
        let trial = self.push_trial(&mobs[k], by, radius, false);
        self.push_trial_through_peers(mobs, k, trial, radius)
    }

    fn push_trial_through_peers(&self, mobs: &[Mob], k: usize, driver: Mob, radius: f32) -> Option<Push> {
        let source = &mobs[k];
        let advance = self.push_change(source, &driver);
        if advance.len() <= SEAM { return None; }
        let peers = self.push_peers(mobs, k, advance);
        if peers.is_empty() { return Some(Push { driver, peer: None }); }
        let before = CurrentPose::at(self, source);
        let hit = peers.first_hit(&before, advance);
        if let Some(hit) = hit {
            if let Some(push) = self.push_gives(source, &before, advance, radius, hit, &peers, mobs) { return Some(push); }
        } else if peers.permits(&before, &CurrentPose::at(self, &driver), None) {
            return Some(Push { driver, peer: None });
        }
        let driver = self.push_limited(source, &before, &peers, advance, radius, false, hit)?;
        Some(Push { driver, peer: None })
    }

    fn push_peers(&self, mobs: &[Mob], k: usize, advance: V) -> CurrentPeers {
        let travel = advance.len() * 2.;
        CurrentPeers::new(self, mobs.iter().enumerate().filter(|(i, m)| *i != k && close(&mobs[k], m, travel)))
    }

    fn push_trial(&self, m: &Mob, by: V, radius: f32, careful: bool) -> Mob {
        let mut trial = m.clone();
        self.slide_mob_body(&mut trial, by.0, by.1, radius, careful);
        trial
    }

    fn push_change(&self, from: &Mob, to: &Mob) -> V {
        let z = if self.floor.tall { to.z - from.z } else { self.floor.ground_at(to.x, to.y) - self.floor.ground_at(from.x, from.y) };
        V(to.x - from.x, to.y - from.y, z)
    }

    fn push_limited(&self, m: &Mob, from: &CurrentPose, peers: &CurrentPeers, by: V, radius: f32, careful: bool, hit: Option<CurrentHit>) -> Option<Mob> {
        let mut by = by * hit.map_or(1., |h| fraction(h, by));
        for _ in 0..=FITS {
            if by.len() <= SEAM { return None; }
            let trial = self.push_trial(m, by, radius, careful);
            let moved = self.push_change(m, &trial);
            if moved.len() <= SEAM { return None; }
            if peers.first_hit(from, moved).is_none() && peers.permits(from, &CurrentPose::at(self, &trial), None) { return Some(trial); }
            by = by * 0.5;
        }
        None
    }

    fn push_gives(&self, source: &Mob, from: &CurrentPose, by: V, radius: f32, hit: CurrentHit, peers: &CurrentPeers, mobs: &[Mob]) -> Option<Push> {
        let other = &mobs[hit.k];
        let mobility = self.crowd_weight(other);
        if mobility <= 0. { return None; }
        let n = V(hit.n.0, hit.n.1, 0.).norm();
        let closing = by.dot(n);
        if closing <= SEAM { return None; }
        let into = closing * (1. - hit.time);
        let weight = self.crowd_weight(source);
        let push = n * (into * mobility / (weight + mobility));
        let peer_radius = (plan(other.figure()).size.0 * 0.5).clamp(RADIUS.0, RADIUS.1);
        let peer_from = CurrentPose::at(self, other);
        // The receiving body can reach someone outside the driver's contact bounds.
        let others = CurrentPeers::new(self, mobs.iter().enumerate().filter(|(_, m)| m.id != source.id && m.id != other.id && close(other, m, push.len())));
        let receiver = self.push_limited(other, &peer_from, &others, push, peer_radius, true, others.first_hit(&peer_from, push))?;
        let gave = self.push_change(other, &receiver).dot(n);
        if gave <= SEAM { return None; }
        let reach = (hit.time + (gave - SEAM) / closing).clamp(0., 1.);
        let driver = self.push_trial(source, by * reach, radius, false);
        let end = CurrentPose::at(self, &driver);
        // The driver must reach the face it is asking the receiver to move.
        let reached = self.push_change(source, &driver).dot(n);
        if reached + 2. * SEAM < closing * hit.time + gave
            || !peers.permits(from, &end, Some(hit.k))
            || !peers.pair_permits(from, &end, hit.k, &CurrentPose::at(self, &receiver))
        { return None; }
        Some(Push { driver, peer: Some((hit.k, receiver)) })
    }
}
