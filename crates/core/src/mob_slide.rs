//! A push moves the parts and equipment that are still borne by a creature.

use crate::state::{Mob, World};
use crate::tuning::{crowd::{SEAM, TURN_NEAR}, wall_pose::FITS};
use crate::wall_pose::Room;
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

    fn sweeps(&self, m: &Mob, room: &Room, base: V, change: V) -> f32 {
        let clear = room.pushed_body(m.figure(), &m.body, &self.body, base, change);
        m.shield.as_ref().map_or(clear, |h| {
            clear * room.pushed_body(Figure::Shield, &h.body, &self.shield, base, change * clear)
        })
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

impl World {
    /// A force can push a creature only along a path cleared by its current body and shield.
    pub(crate) fn slide_mob_body(&self, m: &mut Mob, dx: f32, dy: f32, radius: f32, careful: bool) -> bool {
        if m.rooted() || (dx, dy) == (0., 0.) { return false; }
        let (x, y) = (m.x, m.y);
        let (nx, ny, hit) = crate::nav::slide_at(&self.floor, m.feet_at(), dx, dy, radius, crate::heights::HEAD, &self.sim.walk, careful && !m.flies());
        if (nx, ny) == (x, y) { return hit; }
        let z = m.z;
        let ground = |x, y| if self.floor.tall { z } else { self.floor.ground_at(x, y) };
        let base = V(0., 0., ground(x, y));
        let (wide, high) = plan(m.figure()).size;
        let middle = V(x, y, m.h + high * 0.5);
        let limbs = m.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.)
            .map(|l| (l.at - middle).len() + l.round.sqrt() * 2.).fold(0., Alike::larger);
        let by = V(nx - x, ny - y, ground(nx, ny) - base.2);
        let length = by.len();
        let reach = (wide.larger(high) + m.h + TURN_NEAR).larger(limbs + TURN_NEAR) + length;
        if !Room::may_meet(&self.floor, middle + base, reach) {
            place(m, nx, ny);
            m.room = self.floor.room_of(m.x, m.y);
            return hit;
        }
        let room = Room::around_world(self, middle + base, reach);
        let mut spare = Default::default();
        let (mut from, mut to) = (BodyPose::default(), BodyPose::default());
        from.read(self, m, &mut spare);
        let rig = m.limp.as_ref().map(|l| l.limbs.iter().map(|l| l.at).collect::<Vec<_>>());
        let mut fraction = from.sweeps(m, &room, base, by);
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
            if next_base.2 != base.2 + by.2 * fraction && from.sweeps(m, &room, base, change) < 1. {
                fraction *= 0.5;
                continue;
            }
            to.read(self, m, &mut spare);
            if from.refits(&to, m, &room, base, next_base, change) {
                m.room = self.floor.room_of(m.x, m.y);
                return hit || fraction < 1.;
            }
            fraction *= 0.5;
        }
        (m.x, m.y) = (x, y);
        if let (Some(limp), Some(rig)) = (&mut m.limp, rig) {
            for (limb, at) in limp.limbs.iter_mut().zip(rig) { limb.at = at; }
        }
        true
    }
}
