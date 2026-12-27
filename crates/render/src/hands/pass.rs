//! Two hands meet once and carry each weapon through the same grip on either side of the pass.

use super::{Do, Grains, Hands, floor::HandPose, smooth};
use crate::camera::Camera;
use gem_core::{Player, Weapon, wield::{Hand, WeaponDraw}};
use gem_matter::{Part, V, moves::Grip};

fn travel(start: Grip, end: Grip, u: f32, forward: V, up: V, high: bool) -> Grip {
    let t = smooth(u);
    let arch = 4. * t * (1. - t);
    let by = forward * 0.18 + up * if high { 0.06 } else { -0.21 };
    Grip { at: start.at.lerp(end.at, t) + by * arch, turn: start.turn.blend(end.turn, t) }
}

impl Hands {
    pub(super) fn pass_weapons(&mut self, draw: WeaponDraw, u: f32, p: &Player, cam: &Camera, out: &mut Grains) {
        let lead = p.weapon_hand();
        let [forward, up, right] = [cam.fwd, cam.up, cam.right].map(|a| V(a[0], a[1], a[2]));
        let wound = p.wounds.of(gem_core::wounds::Ail::Arm);
        let bled = (p.wounds.of(gem_core::wounds::Ail::Bleed) * 8.).ceil() as u32;
        let endpoint = |weapon: Weapon, skill: Hand, hand: Hand| {
            let f = p.gear.like(weapon).arm();
            let fitted = crate::weapon_mesh::grip::hold(f).is_some();
            let (x, z) = if hand == skill { (-0.24, if fitted { 0.20 } else { 0.12 }) }
                else { (-0.02, if fitted { 0. } else { -0.14 }) };
            HandPose { f, act: Do::Idle, u: 0., shift: V(x, 0., z - wound * 0.10), left: hand == Hand::Left }
        };
        let grip_for = |weapon, from| {
            let a = endpoint(weapon, lead.other(), from).world(cam);
            let b = endpoint(weapon, lead, from.other()).world(cam);
            travel(a, b, u, forward, up, weapon == draw.weapon)
        };
        let mut parts = std::mem::take(&mut out.spare[0]);
        for hand in Hand::ALL {
            if let Some((weapon, from)) = draw.passing(hand, u) {
                let raised = endpoint(weapon, if u < 0.5 { lead.other() } else { lead }, hand);
                let grip = grip_for(weapon, from);
                let edge = 1. - smooth(u.min(1. - u) * 8.);
                let made = p.loot.get(weapon);
                let carry = raised.at_grip(grip, cam, edge, 0., Some((weapon, made)), &mut parts);
                let f = raised.f;
                let (at, turn) = gem_matter::hands::grip(f, Do::Idle, 0.);
                let part = Part { at: carry.put(at), turn: carry.turn.then(turn) };
                let part = Grains::held_part(f, part, raised.shift, cam, raised.left);
                self.last_held[from.other().index()] = Some(super::place::Seen::at(draw.seat, weapon, raised, part, made));
                let b = self.arm(f, Some(weapon), p, bled);
                out.held_as_on(f, f, b, &parts, raised.shift, cam, 0., 0., raised.left);
                let fitting = if let (Weapon::Found, Some(piece)) = (weapon, &p.gear.piece) {
                    let native = gem_matter::hands::grip(f, Do::Idle, 0.);
                    parts = gem_core::takes::in_grip(piece.figure, piece.grip, native.0, native.1, super::NEARER);
                    Some(piece.figure)
                } else { super::fitting_parts(p, weapon, Do::Idle, 0., &mut parts) };
                if let Some(figure) = fitting {
                    for part in &mut parts {
                        part.at = carry.put(part.at);
                        part.turn = carry.turn.then(part.turn);
                    }
                    if weapon == Weapon::Found {
                        if let Some((figure, body)) = self.piece(&p.gear) {
                            out.held_as_on(f, figure, body, &parts, raised.shift, cam, 0., 0., raised.left);
                        }
                    } else {
                        out.held_as_on(f, figure, self.arm(figure, None, p, 0), &parts, raised.shift, cam, 0., 0., raised.left);
                    }
                }
            } else {
                let reaching = endpoint(draw.weapon, hand, hand);
                let held = grip_for(draw.weapon, draw.hand.other());
                let there = reaching.world(cam);
                let rest = there.at - up * 0.46;
                let contact = smooth(1. - 2. * (u - 0.5).abs());
                let side = if hand == Hand::Left { -1. } else { 1. };
                let beside = held.at - held.turn.2 * 0.14 + right * (0.045 * side);
                let grip = Grip { at: rest.lerp(beside, contact), turn: there.turn.blend(held.turn, contact) };
                reaching.at_grip(grip, cam, 0., 0., None, &mut parts);
                out.held_grip_limbs_open(reaching.f, &parts, reaching.shift, cam, reaching.left, [0., 1. - contact * 0.8]);
            }
        }
        out.spare[0] = parts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::wield::DrawFrom;
    use gem_matter::R;

    #[test]
    fn each_weapon_passes_once_and_the_grip_crosses_without_a_jump() {
        for to in Hand::ALL {
            for other in [None, Some((Weapon::Knife, DrawFrom::OtherHand))] {
                let draw = WeaponDraw { seat: 0, hand: to, weapon: Weapon::Sword, from: DrawFrom::OtherHand, stowed: other };
                for (u, hand) in [(0., to.other()), (0.499, to.other()), (0.5, to), (0.501, to), (1., to)] {
                    assert_eq!(draw.passing(hand, u), Some((draw.weapon, to.other())));
                    assert_eq!(draw.passing(hand.other(), u), other.map(|(w, _)| (w, to)));
                }

                let a = Grip { at: V(0.7, 0.4, -0.2), turn: R::ID };
                let b = Grip { at: V(0.7, -0.4, -0.2), turn: gem_matter::yaw(0.6) };
                let forward = R::ID.0;
                let up = R::ID.2;
                let grip = |u| travel(a, b, u, forward, up, true);
                assert_eq!(grip(0.).at, a.at);
                assert_eq!(grip(1.).at, b.at);
                assert!((grip(0.499).at - grip(0.501).at).len() < 0.004);
                assert!(grip(0.5).at.2 - travel(b, a, 0.5, forward, up, false).at.2 > 0.25);
            }
        }
    }
}
