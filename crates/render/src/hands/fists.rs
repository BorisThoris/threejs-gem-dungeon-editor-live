//! Pose the unarmed guard and push from the player's sleeves.
use crate::{camera::Camera, grains::Grains, weapon_mesh::own::Stamped};
use gem_core::wield::Hand;
use gem_matter::{Act, Figure, Part, R, V, aim, pitch, pose, yaw};

pub(super) fn figure(hand: Hand) -> Figure {
    if hand == Hand::Left { Figure::ArmSatchelLeft } else { Figure::ArmSatchelRight }
}

/// A bare right hand: where it is, how it is turned and how far its fingers are open. The left is its mirror.
#[derive(Clone, Copy)]
pub(super) struct Bare { pub at: V, pub turn: R, pub open: f32 }

/// A bare hand is drawn so many times as far from the eye as its gesture has it: in the same place on the screen,
/// and nearer the size of a hand on a weapon.
const FURTHER: f32 = 1.75;

pub(super) fn draw(out: &mut Grains, cam: &Camera, hand: Hand, body: &Stamped, drift: V, bare: Bare) {
    let mut parts = std::mem::take(&mut out.spare[0]);
    placed(hand, Bare { at: bare.at * FURTHER, ..bare }, &mut parts);
    out.held_fist(figure(hand), body, &parts, drift, cam, bare.open);
    out.spare[0] = parts;
}

pub(super) fn guard((draw, reach, shove): (f32, f32, bool)) -> Bare {
    let open = if shove { gem_matter::smooth(0., 0.85, reach) } else { 0. };
    let guard = yaw(-0.25 - 0.15 * reach + 0.17 * draw).then(pitch(-0.28 + 0.22 * reach - 0.14 * draw));
    let pushing = aim(V(0., -1., 0.), V(0.18, 0., 1.));
    let at = V(0.66 + 0.41 * reach - 0.16 * draw, 0.24 - 0.115 * reach + 0.055 * draw,
        -0.20 + 0.075 * reach + 0.062 * draw);
    Bare { at, turn: guard.blend(pushing, open), open }
}

pub(super) fn placed(hand: Hand, Bare { at, turn: target, open }: Bare, parts: &mut Vec<Part>) {
    let left = hand == Hand::Left;
    let other = |V(x, y, z)| V(x, if left { -y } else { y }, z);
    let turn = R(other(target.0), if left { -other(target.1) } else { target.1 }, other(target.2));
    let figure = figure(hand);
    pose(figure, Act::Idle, 0., parts);
    let (_, cuff) = gem_matter::hands::limb_anchors(figure).into_iter().flatten().next().unwrap();
    // The satchel's grip leaves a gap behind its knuckle plates. Seat the
    // same plates against the closed fist, then let them rise as it opens.
    let side = if left { -1. } else { 1. };
    let plates = yaw(-0.32 * side * (1. - open));
    let offset = other(V(-0.045 * (1. - open), -gem_matter::lerp(0.042, 0.022, open), 0.));
    for &i in hand_plates(figure, cuff) {
        let part = &mut parts[i];
        part.at = offset + plates.go(part.at);
        part.turn = plates.then(part.turn);
    }
    for part in &mut *parts {
        part.at = other(at) + turn.go(part.at);
        part.turn = turn.then(part.turn);
    }
    let base = parts[cuff];
    let wrist = base.at - base.turn.2 * 0.085;
    let shoulder = other(V(0.03, 0.54, -0.55));
    let toward = aim(shoulder - wrist, R::ID.2);
    // Keep the authored cuff and any layered armour on the forearm's route back to the shoulder.
    let bend = |v| toward.go(base.turn.back(v));
    let turn = R(bend(R::ID.0), bend(R::ID.1), bend(R::ID.2));
    for part in &mut parts[cuff..] {
        part.at = wrist + turn.go(part.at - wrist);
        part.turn = turn.then(part.turn);
    }
}

fn hand_plates(figure: Figure, cuff: usize) -> &'static [usize] {
    use std::sync::OnceLock;
    static HANDS: [OnceLock<Vec<usize>>; 2] = [const { OnceLock::new() }; 2];
    HANDS[usize::from(figure == Figure::ArmSatchelRight)].get_or_init(|| {
        let mut plates = Vec::new();
        for slot in &gem_matter::plan(figure).slots {
            let i = slot.part as usize;
            if slot.worn && i < cuff && !plates.contains(&i) { plates.push(i); }
        }
        plates
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_palms_turn_into_the_shove_and_return_to_the_guard() {
        let mut parts = vec![];
        for hand in Hand::ALL {
            for (reach, shove, expect_open) in [(0., false, 0.), (1., false, 0.), (1., true, 1.), (0., true, 0.)] {
                let bare = guard((0., reach, shove));
                placed(hand, bare, &mut parts);
                let open = bare.open;
                let chosen = gem_matter::hands::limb_anchors(figure(hand));
                let (palm, cuff) = chosen[if hand == Hand::Left { 0 } else { 1 }].unwrap();
                let side = if hand == Hand::Left { -1. } else { 1. };
                assert_eq!(open, expect_open);
                assert!(parts[palm].at.1 * side > 0.);
                assert!(parts[cuff].turn.2.0 < -0.65);
                if expect_open > 0. { assert!(-parts[palm].turn.1.0 * side > 0.98); }
                else { assert!(parts[palm].turn.0.0 > 0.85); }
            }
        }
    }
}
