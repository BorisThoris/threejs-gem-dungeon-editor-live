//! Support under the fitted stance. What goes into the floor is taken out of the body's share of the kick.

use super::HOLDS_OUT;
use crate::heights::CLIMB;
use crate::state::{Mob, Mode, World};
use crate::tuning::{falls::{BEARS_UP, SETTLES}, shards::CORE_WEIGHS, wall_pose::{SKIN, SOLE}};
use crate::wall_pose::{Room, breadth};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, Zone, plan};

#[derive(Default)]
pub(super) struct Footing { pub hold: f32, pub brace: f32 }

impl World {
    /// Find what a retained part can plant on and how far its load can travel before tipping.
    pub(super) fn kick_footing(&self, m: &Mob, along: V) -> Footing {
        if !m.grounded() || m.mode == Mode::Down { return Footing::default(); }
        let figure = m.figure();
        let body = plan(figure);
        let palm = m.wants_palm();
        let capacity = m.ground_support().larger(palm.map_or(0., |arm| {
            m.limb(arm) * m.crawl_traction() * m.limp.as_ref().map_or(1., |l| l.holds)
        }));
        if capacity <= 0. { return Footing::default(); }
        // Where weight goes aside, the soles bear only what still pulls down.
        let bears = if crate::adrift::leans(&self.drift, &self.floor, m.x, m.y).is_some() { crate::tuning::adrift::DOWN } else { 1. };
        let [left, right] = m.leg_support();
        let legs = body.slots.iter().any(|s| matches!(s.zone, Zone::LegL | Zone::LegR));
        let base = m.pose_root(&self.floor, 1.);
        let rise = V(0., 0., base.2);
        let mut parts = Vec::new();
        m.stand_in(self, 1., &mut parts, &mut Default::default());

        let mut weighted = V::default();
        let mut mass = 0.;
        let mut soles = Vec::new();
        let mut reach = 0f32;
        for (i, slot) in body.slots.iter().enumerate() {
            let skin = m.body.skin.get(i);
            if slot.thin || slot.zone == Zone::Loose || skin.is_some_and(|s| !s.held) { continue; }
            let part = &parts[slot.part as usize];
            let at = part.put(slot.at) + rise;
            let load = skin.map_or(slot.stuff, |s| s.stuff).weighs().larger(0.) * if slot.core { CORE_WEIGHS } else { 1. };
            weighted = weighted + (at - base) * load;
            mass += load;
            if slot.zone == Zone::Held { continue; }
            let limb = match slot.over {
                Zone::LegL => left,
                Zone::LegR => right,
                zone if palm == Some(zone) && crate::stance::palms(figure, zone).contains(&i) => m.limb(zone),
                _ if !legs => 1.,
                _ => 0.,
            };
            if limb <= 0. { continue; }
            let radius = body.grain * slot.big * breadth(part) * SKIN;
            let V(x, y, z) = at - base;
            reach = reach.larger(x.abs().larger(y.abs()).larger(z.abs()) + radius);
            soles.push((at, radius, limb));
        }
        if mass == 0. { return Footing::default(); }
        let middle = base + weighted * (1. / mass);
        let margin = SOLE + SETTLES;
        let mut room = None;
        let mut footing = Footing::default();
        for (at, radius, limb) in soles {
            let Some(point) = self.brace_point(at, radius, margin, (base, reach + margin), &mut room) else { continue; };
            let hold = capacity * bears * limb * self.grips(point.0, point.1);
            let arm = point - middle;
            let out = arm.dot(along).larger(0.);
            let high = (-arm.2).larger(0.);
            let rise = (high.hypotenuse(out) - high).larger(0.);
            // How much speed would lift the centre of mass around this point of support.
            footing.brace = footing.brace.larger(hold * HOLDS_OUT * (2. * crate::shards::G * bears * rise).sqrt());
            footing.hold = footing.hold.larger(hold);
        }
        footing
    }

    fn brace_point<'a>(&'a self, at: V, radius: f32, margin: f32, (base, reach): (V, f32), room: &mut Option<Room<'a>>) -> Option<V> {
        let V(x, y, z) = at;
        let sole = z - radius;
        let floor = self.floor.bears(x, y, sole + margin - CLIMB);
        if self.floor.tile(x, y).open() && (floor - sole).abs() <= margin {
            return Some(V(x, y, floor));
        }
        if !Room::may_meet(&self.floor, at, radius + margin) { return None; }
        let room = room.get_or_insert_with(|| Room::around_world(self, base, reach));
        let up = V(0., 0., margin);
        let (point, n) = room.sweep_hit(at + up, at - up, radius)?;
        (n.2 >= BEARS_UP).then_some(point - n * radius)
    }
}
