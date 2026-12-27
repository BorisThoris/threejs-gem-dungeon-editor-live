//! A push moves the parts and equipment that are still borne by a creature.

use crate::state::{Mob, World};
use crate::tuning::{crowd::{SEAM, TURN_NEAR}, wall_pose::FITS};
use crate::wall_pose::{BodyContact, Room};
use gem_matter::same::Alike;
use gem_matter::{Figure, Part, V, plan};

#[derive(Default)]
struct BodyPose { body: Vec<Part>, shield: Vec<Part> }

impl BodyPose {
    fn read(&mut self, w: &World, m: &Mob, spare: &mut [Vec<Part>; 2]) {
        m.stand_in(w, 1., &mut self.body, spare);
        if m.shield.is_some() {
            self.shield.clone_from(&self.body);
            m.fit_shield(w, 1., &mut self.shield);
        }
    }

    fn meets(&self, m: &Mob, room: &Room, base: V, change: V) -> (f32, Option<BodyContact>) {
        let (clear, hit) = room.pushed_body(m.figure(), &m.body, &self.body, base, change);
        if let Some(h) = &m.shield {
            let (fraction, shield) = room.pushed_body(Figure::Shield, &h.body, &self.shield, base, change * clear);
            return (clear * fraction, shield.or(hit));
        }
        (clear, hit)
    }

    fn refits(&self, to: &Self, m: &Mob, room: &Room, base: V, next_base: V, change: V) -> bool {
        let fits = |figure, body, from: &[Part], to: &[Part]| {
            !room.stops_pose(figure, body, to, next_base, V(m.x, m.y, next_base.2))
                && room.refit_room(figure, body, from, to, base, next_base, change)
        };
        fits(m.figure(), &m.body, &self.body, &to.body)
            && m.shield.as_ref().is_none_or(|h| fits(Figure::Shield, &h.body, &self.shield, &to.shield))
    }
}

fn place(m: &mut Mob, x: f32, y: f32) {
    let shift = V(x - m.x, y - m.y, 0.);
    if let Some(limp) = &mut m.limp {
        for l in &mut limp.limbs { l.at = l.at + shift; }
    }
    (m.x, m.y) = (x, y);
}

fn body_reach(m: &Mob, length: f32) -> (V, f32) {
    let (wide, high) = plan(m.figure()).size;
    let middle = V(m.x, m.y, m.h + high * 0.5);
    let limbs = m.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.)
        .map(|l| (l.at - middle).len() + l.round.sqrt() * 2.).fold(0., Alike::larger);
    let reach = (wide.larger(high) + m.h + TURN_NEAR).larger(limbs + TURN_NEAR) + length;
    (middle, reach)
}

pub(crate) struct VerticalFit { pub z: f32, pub hit: Option<BodyContact> }

impl World {
    fn vertical_room(&self, m: &Mob, change: f32) -> Option<Room<'_>> {
        let (middle, reach) = body_reach(m, change.abs());
        let at = middle + V(0., 0., m.z);
        Room::may_meet(&self.floor, at, reach).then(|| Room::around_world(self, at, reach))
    }

    /// Supporting scenery must still present an upward face to some attached part.
    pub(crate) fn room_bears_body(&self, m: &Mob, down: f32, slope: f32) -> bool {
        let Some(room) = self.vertical_room(m, down) else { return false; };
        let mut from = BodyPose::default();
        from.read(self, m, &mut Default::default());
        let (_, met) = from.meets(m, &room, V(0., 0., m.z), V(0., 0., -down));
        met.is_some_and(|h| h.normal.2 >= slope)
    }

    /// A vertical move sweeps the fitted body and its shield, then certifies the new fit.
    pub(crate) fn fit_body_height(&self, m: &Mob, z: f32) -> VerticalFit {
        let dz = z - m.z;
        let free = VerticalFit { z, hit: None };
        if dz == 0. { return free; }
        let Some(room) = self.vertical_room(m, dz) else { return free; };
        let mut spare = Default::default();
        let mut from = BodyPose::default();
        from.read(self, m, &mut spare);
        let base = V(0., 0., m.z);
        let (mut fraction, mut hit) = from.meets(m, &room, base, V(0., 0., dz));
        let mut trial = None;
        let mut to = BodyPose::default();
        for _ in 0..=FITS {
            let next = if fraction == 1. { z } else { m.z + dz * fraction };
            if next == m.z { break; }
            let candidate = trial.get_or_insert_with(|| m.clone());
            candidate.z = next;
            to.read(self, candidate, &mut spare);
            let rise = V(0., 0., next);
            if from.refits(&to, candidate, &room, base, rise, rise - base) {
                return VerticalFit { z: next, hit };
            }
            fraction *= 0.5;
            hit = None;
        }
        VerticalFit { z: m.z, hit }
    }

    /// A force can push a creature only along a path cleared by its current body and shield.
    pub(crate) fn slide_mob_body(&self, m: &mut Mob, dx: f32, dy: f32, radius: f32, careful: bool) -> bool {
        self.slide_mob_contact(m, dx, dy, radius, careful).0
    }

    /// The fitted grain and surface that stopped the move, when they could be identified.
    pub(crate) fn slide_mob_contact(&self, m: &mut Mob, dx: f32, dy: f32, radius: f32, careful: bool) -> (bool, Option<BodyContact>) {
        if m.rooted() || (dx, dy) == (0., 0.) { return (false, None); }
        let (x, y) = (m.x, m.y);
        let (nx, ny, hit) = crate::nav::slide_at(&self.floor, m.feet_at(), dx, dy, radius, crate::heights::HEAD, &self.sim.walk, careful && !m.flies());
        if (nx, ny) == (x, y) { return (hit, None); }
        let z = m.z;
        let ground = |x, y| if self.floor.tall { z } else { self.floor.ground_at(x, y) };
        let base = V(0., 0., ground(x, y));
        let by = V(nx - x, ny - y, ground(nx, ny) - base.2);
        let length = by.len();
        let (middle, reach) = body_reach(m, length);
        let middle = middle + base;
        if !Room::may_meet(&self.floor, middle, reach) {
            place(m, nx, ny);
            m.room = self.floor.room_of(m.x, m.y);
            return (hit, None);
        }
        let room = Room::around_world(self, middle, reach);
        let mut spare = Default::default();
        let (mut from, mut to) = (BodyPose::default(), BodyPose::default());
        from.read(self, m, &mut spare);
        let rig = m.limp.as_ref().map(|l| l.limbs.iter().map(|l| l.at).collect::<Vec<_>>());
        let (mut fraction, mut met) = from.meets(m, &room, base, by);
        for _ in 0..=FITS {
            if fraction * length <= SEAM { break; }
            // Retry from the same muscles and joints each time, so a failed fit spends nothing.
            if let (Some(limp), Some(rig)) = (&mut m.limp, &rig) {
                for (limb, &at) in limp.limbs.iter_mut().zip(rig) { limb.at = at; }
            }
            (m.x, m.y) = (x, y);
            place(m, x + by.0 * fraction, y + by.1 * fraction);
            let next_base = V(0., 0., ground(m.x, m.y));
            let change = V(m.x - x, m.y - y, next_base.2 - base.2);
            // On a slope the shorter move can put the feet at a different height.
            if next_base.2 != base.2 + by.2 * fraction && from.meets(m, &room, base, change).0 < 1. {
                fraction *= 0.5;
                met = None;
                continue;
            }
            to.read(self, m, &mut spare);
            if from.refits(&to, m, &room, base, next_base, change) {
                m.room = self.floor.room_of(m.x, m.y);
                return (hit || fraction < 1., met);
            }
            fraction *= 0.5;
            met = None;
        }
        (m.x, m.y) = (x, y);
        if let (Some(limp), Some(rig)) = (&mut m.limp, rig) {
            for (limb, at) in limp.limbs.iter_mut().zip(rig) { limb.at = at; }
        }
        (true, met)
    }
}
