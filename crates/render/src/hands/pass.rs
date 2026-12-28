//! Two hands meet once and carry each weapon through the same grip on either side of the pass.

use super::{Do, Grains, Hands, floor::{HandPose, carry_parts}, smooth};
use crate::camera::Camera;
use gem_core::{Player, Weapon, wield::{Hand, WeaponDraw}};
use gem_matter::{Part, R, V, moves::Grip};

fn travel(start: Grip, end: Grip, u: f32, forward: V, up: V, high: bool) -> Grip {
    carry_along(start, end, u, forward * 0.18 + up * if high { 0.06 } else { -0.21 })
}

pub(super) fn carry_along(start: Grip, end: Grip, u: f32, arc: V) -> Grip {
    let t = smooth(u);
    Grip { at: start.at.lerp(end.at, t) + arc * (4. * t * (1. - t)), turn: start.turn.blend(end.turn, t) }
}

/// Put the same physical palm into the other mirrored frame.
fn in_frame(part: Part, from: HandPose, into: HandPose, cam: &Camera) -> Part {
    if from.left == into.left { return part; }
    let part = Grains::held_part(from.f, part, from.shift, cam, from.left);
    let [eye, fw, right, up] = [cam.eye, cam.fwd, cam.right, cam.up].map(|v| V(v[0], v[1], v[2]));
    let fit = super::Fit::of(into.f, cam.tan);
    let side = if into.left { -1. } else { 1. };
    let local = |v: V| fit.unput(V(v.dot(fw), v.dot(right) * side, v.dot(up)));
    Part { at: local(part.at - eye) - into.shift, turn: R(local(part.turn.0), local(-part.turn.1), local(part.turn.2)) }
}

fn palm_motion(receiving: bool, u: f32) -> (f32, f32) {
    // The support palm steps toward the main grip. The first hand gives way as it arrives.
    let t = if receiving { smooth((u - 0.12) / 0.43) } else { smooth((u - 0.45) / 0.43) };
    let arc = 4. * t * (1. - t);
    let release = if receiving { 0. } else { smooth((u - 0.39) / 0.09) * (1. - smooth((u - 0.68) / 0.20)) };
    (t, arc.max(release))
}

fn trade_palms(start: HandPose, end: HandPose, cam: &Camera, u: f32, sides: &mut [Vec<Part>; 2]) -> [f32; 2] {
    let before = u < 0.5;
    let raised = if before { start } else { end };
    let anchors = gem_matter::hands::limb_anchors(start.f);
    let wrists = sides.each_ref().map(|parts| anchors.map(|anchor| anchor.map(|(palm, cuff)| [parts[palm], parts[cuff]])));
    let mut open = [0.; 2];
    let parts = &mut sides[usize::from(!before)];
    for (side, anchor) in anchors.into_iter().enumerate() {
        let Some((palm, cuff)) = anchor else { continue };
        let from = if before { side } else { 1 - side };
        let (Some(a), Some(b)) = (wrists[0][from], wrists[1][1 - from]) else { continue };
        let (t, away) = palm_motion(from == 0, u);
        let outward = V(-0.02, if side == 0 { -0.13 } else { 0.13 }, 0.) * away;
        open[side] = away;
        for (index, (a, b)) in [palm, cuff].into_iter().zip(a.into_iter().zip(b)) {
            let a = in_frame(a, start, raised, cam);
            let b = in_frame(b, end, raised, cam);
            parts[index] = Part { at: a.at.lerp(b.at, t) + outward, turn: a.turn.blend(b.turn, t) };
        }
    }
    open
}

impl Hands {
    pub(super) fn pass_long_weapon(&mut self, draw: WeaponDraw, u: f32, p: &Player, cam: &Camera, out: &mut Grains) {
        let weapon = draw.weapon;
        let f = p.gear.like(weapon).arm();
        let made = p.loot.get(weapon);
        let (act, phase) = if weapon == Weapon::Crossbow { super::crossbow::phase(p, true, 99.) }
            else if weapon == Weapon::Bow { (Do::Cast, 0.) } else { (Do::Idle, 0.) };
        let (closer, lift) = super::ready_weapon_offset(weapon, f);
        let wound = p.wounds.of(gem_core::wounds::Ail::Arm);
        let start = HandPose { f, act, u: phase, shift: V(-closer, 0., lift - wound * 0.10), left: draw.hand == Hand::Right };
        let end = HandPose { left: !start.left, ..start };
        let [forward, up] = [cam.fwd, cam.up].map(|v| V(v[0], v[1], v[2]));
        let grip = carry_along(start.world(cam), end.world(cam), u, forward * 0.25 - up * 0.12);
        let edge = 1. - smooth(u.min(1. - u) * 8.);
        let before = u < 0.5;
        let raised = if before { start } else { end };

        let mut sides = std::mem::take(&mut out.spare);
        let first = start.at_grip(grip, cam, edge, 0., Some((weapon, made)), &mut sides[0]);
        let last = end.at_grip(grip, cam, edge, 0., Some((weapon, made)), &mut sides[1]);
        let carry = if before { first } else { last };
        let open = trade_palms(start, end, cam, u, &mut sides);
        let parts = &mut sides[usize::from(!before)];
        let (at, turn) = gem_matter::hands::grip(f, act, phase);
        let part = Part { at: carry.put(at), turn: carry.turn.then(turn) };
        let part = Grains::held_part(f, part, raised.shift, cam, raised.left);
        self.last_held[draw.hand.index()] = Some(super::place::Seen::at(draw.seat, weapon, raised, part, made));
        let bled = (p.wounds.of(gem_core::wounds::Ail::Bleed) * 8.).ceil() as u32;
        let body = self.arm(f, Some(weapon), p, bled);
        out.held_with_open_grips(f, f, body, parts, raised.shift, cam, 0., 0., raised.left, open);

        if let Some(head) = super::fitting_parts(p, weapon, act, phase, parts) {
            carry_parts(carry, parts);
            out.held_as_on(f, head, self.arm(head, None, p, 0), parts, raised.shift, cam, 0., 0., raised.left);
        }
        let string = if weapon == Weapon::Bow { crate::weapon_mesh::bow_nock(parts) } else { None };
        if let Some((figure, shaft)) = super::shaft_at(p, weapon, act, phase) {
            let tail = string.unwrap_or_else(|| carry.put(shaft.at));
            let shaft = Part { at: tail, turn: carry.turn.then(shaft.turn) };
            super::shaft(figure, shaft.at, shaft.turn, parts);
            out.held_as_on(f, figure, self.arm(figure, None, p, 0), parts, raised.shift, cam, 0., 0., raised.left);
            self.ready_shaft = Some(crate::scene::ReadyShaft { seat: draw.seat, figure,
                pose: Grains::held_part(f, shaft, raised.shift, cam, raised.left) });
        }
        out.spare = sides;
    }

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
                    carry_parts(carry, &mut parts);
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

    #[test]
    fn both_palms_and_the_shaft_survive_the_mirror_at_the_middle_of_a_pass() {
        let w = gem_core::World::lab(7);
        let mut cam = Camera::default();
        cam.follow(&w, 0., gem_core::View { yaw: 0.3, pitch: -0.15 }, 1., 0., false);
        cam.tan = (0.8, 0.45);
        let axis = |v: [f32; 3]| V(v[0], v[1], v[2]);
        for (weapon, act) in [(Weapon::Greatsword, Do::Idle), (Weapon::Bow, Do::Cast), (Weapon::Crossbow, Do::Carry)] {
            let f = weapon.arm();
            for left in [false, true] {
                let start = HandPose { f, act, u: 0., shift: V(-0.02, 0., 0.07), left };
                let end = HandPose { left: !left, ..start };
                let mut p = w.player.clone();
                p.arms.arrows = 2;
                let sample = |u: f32| {
                    let grip = carry_along(start.world(&cam), end.world(&cam), u, axis(cam.fwd) * 0.25 - axis(cam.up) * 0.12);
                    let mut sides = [Vec::new(), Vec::new()];
                    let a = start.at_grip(grip, &cam, 0., 0., None, &mut sides[0]);
                    let b = end.at_grip(grip, &cam, 0., 0., None, &mut sides[1]);
                    trade_palms(start, end, &cam, u, &mut sides);
                    let after = u >= 0.5;
                    let posed = if after { end } else { start };
                    let limbs = gem_matter::hands::limb_anchors(f);
                    let parts = &sides[usize::from(after)];
                    let world = |part| Grains::held_part(f, part, posed.shift, &cam, posed.left).at;
                    let palms = [0, 1].map(|i| world(parts[limbs[if after { 1 - i } else { i }].unwrap().0]));
                    let tail = super::super::shaft_at(&p, weapon, act, 0.).map(|(_, part)| {
                        let carry = if after { b } else { a };
                        world(Part { at: carry.put(part.at), turn: R::ID })
                    });
                    (palms, tail)
                };
                let (from, first_tail) = sample(0.499);
                let (to, last_tail) = sample(0.501);
                for (a, b) in from.into_iter().zip(to) { assert!((a - b).len() < 0.015, "{weapon:?} {left}: {a:?} to {b:?}"); }
                assert!((from[0] - from[1]).len() > 0.065, "{weapon:?} {left}: palms at {from:?} overlap");
                if let (Some(a), Some(b)) = (first_tail, last_tail) { assert!((a - b).len() < 0.015); }
            }
        }
    }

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
