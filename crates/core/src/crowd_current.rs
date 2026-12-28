//! The fitted parts that a quiet force must leave clear as it moves a creature.

use super::{turn_overlap, super::{Meeting, Standing, Volume, crosses_bound, edges, refit::crossing_paths}};
use crate::state::{Mob, Mode, World};
use crate::tuning::crowd::SEAM;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Part, V, plan};

pub(crate) struct CurrentPose { id: u32, stand: Standing }

impl CurrentPose {
    pub(crate) fn of(m: &Mob, center: V, body: &[Part], shield: &[Part]) -> Self {
        let mut stand = Standing::from_parts(m, center, body);
        if let Some(held) = &m.shield {
            let f = Figure::Shield;
            let base = V(0., 0., center.2);
            let volumes = shield.iter().zip(edges(f)).map(|(&part, edge)| Volume::of(part, base, &held.body, plan(f), edge));
            for part in volumes {
                if let Some(v) = part {
                    stand.reach.0 = stand.reach.0.larger((v.at.0 - center.0).abs() + v.extent.0);
                    stand.reach.1 = stand.reach.1.larger((v.at.1 - center.1).abs() + v.extent.1);
                }
                stand.parts.push(part);
            }
        }
        Self { id: m.id, stand }
    }

    pub(crate) fn at(w: &World, m: &Mob) -> Self {
        let (mut body, mut shield, mut spare) = (Vec::new(), Vec::new(), Default::default());
        Self::read(w, m, &mut body, &mut shield, &mut spare)
    }

    /// Sweep with both bodies in the starting frame and their relative displacement.
    pub(crate) fn sweep(&self, other: &Self, by: V) -> Option<CurrentSweep> {
        if self.id == other.id { return None; }
        let gap = other.stand.center - self.stand.center;
        let edge = |g: f32, d: f32| g - g.clamp(0f32.smaller(d), 0f32.larger(d));
        if !self.stand.neighbors(&other.stand, V(edge(gap.0, by.0), edge(gap.1, by.1), 0.)) { return None; }
        let mut first: Option<CurrentSweep> = None;
        for a in self.stand.parts.iter().flatten() { for b in other.stand.parts.iter().flatten() {
            let Some((met, face)) = swept_face(a, b, by) else { continue };
            if first.is_none_or(|hit| met.time < hit.time) {
                first = Some(CurrentSweep { time: met.time, n: met.n, faces: [face; 2] });
            } else if let Some(hit) = &mut first && hit.time == met.time {
                // The two outer faces bound the ways left between simultaneous contacts.
                let side = by.cross(face).2;
                if side < by.cross(hit.faces[0]).2 { hit.faces[0] = face; }
                if side > by.cross(hit.faces[1]).2 { hit.faces[1] = face; }
            }
        } }
        first
    }

    pub(crate) fn permits(&self, to: &Self, other: &Self, other_to: &Self) -> bool {
        clear_pair(&self.stand, &to.stand, &other.stand, &other_to.stand)
    }

    fn read(w: &World, m: &Mob, body: &mut Vec<Part>, shield: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Self {
        m.stand_in(w, 1., body, spare);
        if m.shield.is_some() {
            shield.clone_from(body);
            m.fit_shield(w, 1., shield);
        }
        let z = if w.floor.tall { m.z } else { w.floor.ground_at(m.x, m.y) };
        Self::of(m, V(m.x, m.y, z), body, shield)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CurrentHit { pub(crate) k: usize, pub(crate) time: f32, pub(crate) n: V }

#[derive(Clone, Copy)]
pub(crate) struct CurrentSweep { pub(crate) time: f32, pub(crate) n: V, pub(crate) faces: [V; 2] }

/// These snapshots last only as long as the supplied peers stay in place.
pub(crate) struct CurrentPeers(Vec<(usize, CurrentPose)>);

impl CurrentPeers {
    pub(crate) fn new<'a>(w: &World, peers: impl Iterator<Item = (usize, &'a Mob)>) -> Self {
        let (mut body, mut shield, mut spare) = (Vec::new(), Vec::new(), Default::default());
        Self(peers.filter(|(_, m)| m.fightable() && m.mode != Mode::Away)
            .map(|(k, m)| (k, CurrentPose::read(w, m, &mut body, &mut shield, &mut spare))).collect())
    }

    pub(crate) fn is_empty(&self) -> bool { self.0.is_empty() }

    pub(crate) fn first_hit(&self, from: &CurrentPose, by: V) -> Option<CurrentHit> {
        self.0.iter().filter_map(|(k, fixed)| from.sweep(fixed, by).map(|hit| (*k, fixed.id, hit)))
            .min_by(|a, b| a.2.time.against(&b.2.time).then_with(|| a.1.cmp(&b.1)))
            .map(|(k, _, hit)| CurrentHit { k, time: hit.time, n: hit.n })
    }

    pub(crate) fn permits(&self, from: &CurrentPose, to: &CurrentPose, skip: Option<usize>) -> bool {
        self.0.iter().all(|(k, fixed)| {
            fixed.id == from.id || Some(*k) == skip || clear_pair(&from.stand, &to.stand, &fixed.stand, &fixed.stand)
        })
    }

    pub(crate) fn pair_permits(&self, from: &CurrentPose, to: &CurrentPose, k: usize, moved: &CurrentPose) -> bool {
        self.0.iter().find(|(peer, fixed)| *peer == k && fixed.id == moved.id && fixed.id != from.id)
            .is_some_and(|(_, fixed)| clear_pair(&from.stand, &to.stand, &fixed.stand, &moved.stand))
    }
}

fn swept_face(a: &Volume, b: &Volume, by: V) -> Option<(Meeting, V)> {
    let gap = b.at - a.at;
    let extent = a.extent + b.extent;
    if !crosses_bound(gap.0, gap.0 - by.0, extent.0) || !crosses_bound(gap.1, gap.1 - by.1, extent.1)
        || !crosses_bound(gap.2, gap.2 - by.2, extent.2) { return None; }
    let way = if gap.len() > SEAM { gap } else { by };
    if let Some(before) = turn_overlap(a, b, way, 0.) {
        // A load already resting here can leave or move along its face.
        if by.dot(before.n) <= SEAM { return None; }
        // Where the fitted shapes start crossed, find the surface on the incoming side of the overlap.
        let face = a.meets(b, V::default(), V::default(), by, way, false)
            .filter(|met| met.time > 0. && by.dot(met.n) > SEAM).map_or(before.n, |met| met.n);
        return Some((before, face));
    }
    let met = a.meets(b, by, V::default(), by, way, false)?;
    (by.dot(met.n) > SEAM).then_some((met, met.n))
}

fn clear_pair(from: &Standing, to: &Standing, fixed: &Standing, moved: &Standing) -> bool {
    if crossing_paths(from, to, fixed, moved) { return false; }
    if !from.neighbors(fixed, fixed.center - from.center) && !to.neighbors(moved, moved.center - to.center) { return true; }
    let way = fixed.center - from.center;
    to.parts.iter().zip(&from.parts).filter_map(|(to, from)| to.as_ref().zip(from.as_ref())).all(|(b, a)| {
        moved.parts.iter().zip(&fixed.parts).filter_map(|(to, from)| to.as_ref().zip(from.as_ref())).all(|(d, c)| {
            let before = turn_overlap(a, c, way, 0.);
            if let Some(was) = before {
                // The old load may open, but the near face cannot move farther through it.
                let n = was.n;
                let end = (d.at - b.at).dot(n);
                let more = (b.at - a.at - d.at + c.at).dot(n) + b.width(n) + d.width(n) - a.width(n) - c.width(n);
                if more > SEAM && end < -SEAM { return false; }
            }
            turn_overlap(b, d, way, 0.).is_none_or(|now| now.deep <= before.map_or(0., |was| was.deep) + SEAM)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::R;

    fn box_at(id: u32, at: V) -> CurrentPose {
        let half = V(0.1, 0.1, 0.1);
        let part = Volume::new(Part { at, turn: R::ID }, V::default(), half);
        CurrentPose { id, stand: Standing { parts: vec![Some(part)], center: at, reach: (half.0, half.1) } }
    }

    #[test]
    fn current_meets_the_first_peer_at_the_height_it_actually_moves() {
        let root = box_at(1, V(0., 0., 0.));
        let by = V(0.8, 0., 0.);
        let peers = CurrentPeers(vec![(2, box_at(2, V(0.5, 0., 0.))), (3, box_at(3, V(0.25, 0., 0.4))),
            (4, box_at(4, V(0.5, 0., 0.))), (1, box_at(1, V(0.1, 0., 0.)))]);
        let hit = peers.first_hit(&root, by).expect("the lower creature blocks the sweep");
        assert_eq!((hit.k, hit.n), (2, V(1., 0., 0.)));
        assert!((hit.time - 0.3 / by.0).abs() < SEAM, "{}", hit.time);
        assert!(!peers.permits(&root, &box_at(1, by), None), "clear endpoints still cross the peer");
    }

    #[test]
    fn a_yielding_peer_must_make_room_on_the_same_clock() {
        let root = box_at(1, V(0., 0., 0.));
        let peers = CurrentPeers(vec![(2, box_at(2, V(0.18, 0., 0.)))]);
        let by = V(0.25, 0., 0.);
        let forward = box_at(1, by);
        let back = box_at(1, by * -1.);
        assert!(peers.first_hit(&root, by).is_some());
        assert!(peers.first_hit(&root, by * -1.).is_none());
        assert!(!peers.permits(&root, &forward, None), "an old load cannot pass through the far face");
        assert!(peers.permits(&root, &back, None));
        assert!(peers.pair_permits(&root, &forward, 2, &box_at(2, V(0.18, 0., 0.) + by)));
        assert!(!peers.pair_permits(&root, &forward, 2, &box_at(2, V(0.2, 0., 0.))));
    }
}
