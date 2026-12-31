//! Keep a named floor weapon in the world until the player's hand reaches its grip.

use super::{Fit, smooth, strap};
use crate::{camera::Camera, grains::Grains, weapon_mesh::own::Stamped};
use gem_core::{Player, Weapon, ether::Body, wield::{FloorPickup, Hand}};
use gem_matter::{Act, Figure, Part, R, V, aim, moves::{Grip, hold}, pose};

const PICKUP_SKIN: u32 = 1 << 25;

pub(super) struct Pickup {
    found: FloorPickup,
    figure: Figure,
    body: Body,
    fitting: Option<((Figure, bool), Body)>,
}

impl Pickup {
    pub(super) fn new(found: FloorPickup, player: &Player, rev: &mut u32) -> Self {
        let (figure, body, _) = gem_core::seen::blade_of(player, found.weapon, *rev);
        *rev = body.rev;
        let fitting = player.gear.attachment(found.weapon).map(|look| {
            let body = gem_core::gear::hand(look.0, None, &player.gear, *rev);
            *rev = body.rev;
            (look, body)
        });
        Self { found, figure, body, fitting }
    }

    pub(super) fn matches(&self, seat: usize, hand: Hand, weapon: Weapon) -> bool {
        (self.found.seat, self.found.hand, self.found.weapon) == (seat, hand, weapon)
    }

    fn lifted(&self, ready: Grip, blend: f32) -> Grip {
        let up = smooth(blend);
        let floor = self.found.grip;
        Grip { at: floor.at.lerp(ready.at, up) + V(0., 0., 0.24 * up * (1. - up)),
            turn: floor.turn.blend(ready.turn, up) }
    }

    pub(super) fn draw(&self, away: bool, f: Figure, act: Act, u: f32, shift: V,
        cam: &Camera, left: bool, out: &mut Grains, (reach, lift): (f32, f32), dressed: Option<(&Stamped, Option<gem_core::make::Make>)>,
    ) {
        let pose = HandPose { f, act, u, shift, left };
        let ready = pose.world(cam);
        let weapon = self.lifted(ready, lift);
        let pulling = lift > 0. && dressed.is_some();
        if !pulling {
            let mut parts = std::mem::take(&mut out.spare[0]);
            hold(self.figure, &weapon, &mut parts);
            if !out.loose_weapon(self.figure, &self.body, &parts, 0., 1.) {
                out.body(PICKUP_SKIN, self.figure, &self.body, 0., 0., 0., |one, _| one.clone_from(&parts));
            }
            out.spare[0] = parts;
            if let Some((look, _)) = &self.fitting { out.world_fitting(*look, weapon.at, weapon.turn); }
        }
        if away { return; }

        let contact = smooth(reach);
        let hand = if reach < 1. {
            let from = ready.at - V(0., 0., 0.32);
            let over = contact * (1. - contact) * 0.96;
            Grip { at: from.lerp(weapon.at, contact) + V(0., 0., over), turn: ready.turn.blend(weapon.turn, contact) }
        } else { weapon };
        let blend = smooth(lift);
        let open = if self.found.weapon.needs_both_hands() { 1. - smooth(blend * 1.5) } else { 0. };
        let mut parts = std::mem::take(&mut out.spare[0]);
        let carry = pose.at_grip(hand, cam, blend, open, dressed.map(|(_, made)| (self.found.weapon, made)), &mut parts);
        if let Some((body, made)) = dressed.filter(|_| pulling) {
            out.held_gripping_on(f, f, body, &parts, shift, cam, 0., 0., left, open);
            if let Some((look, body)) = &self.fitting {
                let grip = gem_matter::hands::grip(f, act, u);
                super::shaped_fitting(*look, self.found.weapon, made, grip, &mut parts);
                carry_parts(carry, &mut parts);
                out.held_as_on(f, look.0, body, &parts, shift, cam, 0., 0., left);
            }
        } else {
            out.held_grip_limbs_open(f, &parts, shift, cam, left, [open, 1. - gem_matter::smooth(0.62, 1., reach)]);
        }
        out.spare[0] = parts;
    }

}

/// Move something with the same transform as the weapon carried by the hand.
pub(super) fn carry_parts(carry: Part, parts: &mut [Part]) {
    for part in parts {
        part.at = carry.put(part.at);
        part.turn = carry.turn.then(part.turn);
    }
}

/// Authored first-person parts, which can be posed at any world grip.
#[derive(Clone, Copy)]
pub(super) struct HandPose {
    pub f: Figure,
    pub act: Act,
    pub u: f32,
    pub shift: V,
    pub left: bool,
}

impl HandPose {
    pub fn world_part(self, cam: &Camera) -> Part {
        let (at, turn) = gem_matter::hands::grip(self.f, self.act, self.u);
        Grains::held_part(self.f, Part { at, turn }, self.shift, cam, self.left)
    }

    pub fn world(self, cam: &Camera) -> Grip {
        let part = self.world_part(cam);
        Grip { at: part.at, turn: aim(part.turn.2, part.turn.0) }
    }

    pub(super) fn carry(self, from: Part, hand: Grip, cam: &Camera, blend: f32) -> Part {
        let Self { f, shift, left, .. } = self;
        let Part { at, turn } = from;
        let [eye, fw, right, up] = [cam.eye, cam.fwd, cam.right, cam.up].map(|v| V(v[0], v[1], v[2]));
        let fit = Fit::of(f, cam.tan);
        let side = if left { -1. } else { 1. };
        let local = |v: V| fit.unput(V(v.dot(fw), v.dot(right) * side, v.dot(up)));
        let destination = local(hand.at - eye) - shift;
        let grip = R(local(hand.turn.0), local(hand.turn.1 * side), local(hand.turn.2));
        let grip = R(grip.0.lerp(turn.0, blend), grip.1.lerp(turn.1, blend), grip.2.lerp(turn.2, blend));
        let go = |axis| grip.go(turn.back(axis));
        let turn = R(go(R::ID.0), go(R::ID.1), go(R::ID.2));
        Part { at: destination - turn.go(at), turn }
    }

    pub fn at_grip(self, hand: Grip, cam: &Camera, blend: f32, open: f32,
        shape: Option<(Weapon, Option<gem_core::make::Make>)>, parts: &mut Vec<Part>,
    ) -> Part {
        let Self { f, act, u, shift, .. } = self;
        let (at, turn) = gem_matter::hands::grip(f, act, u);
        let carry = self.carry(Part { at, turn }, hand, cam, blend);
        if let Some((weapon, made)) = shape && made.is_some() && weapon.info().balls > 0 {
            gem_matter::hands::shaped_gun(f, act, u, gem_core::make::proportions(weapon, made), parts);
        } else { pose(f, act, u, parts); }
        if let Some((weapon, made)) = shape { super::shape(parts, weapon, made, act, u, true); }
        carry_parts(carry, parts);
        strap::release_grip(f, parts, open, shift);
        // Keep the sleeve coming from the player as the wrist turns around the floor grip.
        for (i, (palm, cuff)) in gem_matter::hands::limb_anchors(f).into_iter().flatten().enumerate() {
            let wrist = parts[palm].at;
            let root = V(0.10, if i == 0 { -0.60 } else { 0.60 }, -1.65) - shift;
            let incoming = (root - wrist).norm();
            let cuff = &mut parts[cuff];
            cuff.at = (wrist + incoming * 0.15).lerp(cuff.at, blend);
            cuff.turn.2 = incoming.lerp(cuff.turn.2, blend).norm();
        }
        carry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    #[test]
    fn the_weapon_stays_at_its_floor_grip_until_the_reaching_hand_connects() {
        for hand in Hand::ALL {
            let mut world = World::lab(7);
            world.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
            assert!(world.equip_in(hand, Weapon::Greatsword).is_empty());
            assert!(world.lay_arm(Weapon::Greatsword));
            assert!(world.equip_in(hand, Weapon::Sword).is_empty());
            let lost = world.lost.last().unwrap();
            let id = lost.id;
            let at = lost.parts[0].at + V(0., 0., world.floor.ground_at(lost.at.0, lost.at.1));
            world.events.clear();
            world.lab_takes(id);
            let found = world.events.iter().find_map(|e| e.floor_pickup()).unwrap();
            let pickup = Pickup::new(found, &world.player, &mut 0);
            assert!(pickup.matches(world.seated(), hand, Weapon::Greatsword));
            assert!(!pickup.matches(world.seated() + 1, hand, Weapon::Greatsword));
            assert!(!pickup.matches(world.seated(), hand.other(), Weapon::Greatsword));
            let ready = Grip { at: found.grip.at + V(0.1, 0.3, 1.), turn: R::ID };
            let mut parts = Vec::new();
            hold(pickup.figure, &pickup.lifted(ready, 0.), &mut parts);
            assert!((parts[0].at - at).len() < 0.015);
            assert!(pickup.lifted(ready, 0.5).at.2 > found.grip.at.2 + 0.5);
            assert!((pickup.lifted(ready, 1.).at - ready.at).len() < 0.001);
        }
    }
}
