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

fn close(a: &Mob, b: &Mob, travel: f32) -> bool {
    a.limp.is_some() || b.limp.is_some() || (a.x - b.x).hypotenuse(a.y - b.y) <= reach(a) + reach(b) + travel
}

fn fraction(hit: CurrentHit, by: V) -> f32 {
    (hit.time - SEAM / by.dot(hit.n).larger(SEAM)).clamp(0., 1.)
}

struct Push { driver: Mob, peer: Option<(usize, Mob)> }

pub(crate) enum FlightStop { Free, Room, Peer { at: usize, faces: [V; 2] }, Fit }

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

    /// Keep a launched body at the first fitting pose before anything else receives its speed.
    pub(crate) fn flung_path(&self, mobs: &[Mob], k: usize, by: V, radius: f32) -> (Mob, FlightStop) {
        let source = &mobs[k];
        let mut trial = source.clone();
        let walled = self.slide_mob_body(&mut trial, by.0, by.1, radius, false);
        let stop = if walled { FlightStop::Room } else { FlightStop::Free };
        let advance = self.push_change(source, &trial);
        if advance.len() <= SEAM { return (trial, stop); }
        let peers = self.push_peers(mobs, k, advance);
        if peers.is_empty() { return (trial, stop); }
        let before = CurrentPose::at(self, source);
        let hit = peers.first_hit(&before, advance);
        if hit.is_none() && peers.permits(&before, &CurrentPose::at(self, &trial), None) { return (trial, stop); }
        let stopped = self.push_limited(source, &before, &peers, advance, radius, false, hit).unwrap_or_else(|| source.clone());
        if let Some(hit) = hit {
            let reached = self.push_change(source, &stopped).dot(hit.n);
            if reached + 2. * SEAM >= advance.dot(hit.n) * hit.time {
                return (stopped, FlightStop::Peer { at: hit.k, faces: hit.faces });
            }
        }
        // A part can fail to fit as it turns even when the straight slide found no face to strike.
        (stopped, FlightStop::Fit)
    }

    fn body_push(&self, mobs: &[Mob], k: usize, by: V, radius: f32) -> Option<Push> {
        let source = &mobs[k];
        let driver = self.push_trial(source, by, radius, false);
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
