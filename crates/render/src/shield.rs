//! A shield yields around its grip. Only the hand that took the blow gets the impulse.

use gem_core::{Event, wield::Hand};
use gem_matter::{Act, Figure, Part, R, V, moves::Grip, pitch, roll, shields::{GRIP_DEPTH, MIDDLE, NEAR}, yaw};

pub(crate) fn impacts(jolts: &mut [f32; 2], seat: usize, events: &[Event], dt: f32) {
    for jolt in jolts.iter_mut() { *jolt = (*jolt - dt * 5.).max(0.); }
    for (who, hand) in events.iter().filter_map(|e| e.shield_block()) {
        if who == seat { jolts[hand.index()] = 1.; }
    }
}

pub(crate) fn mount(out: &mut Vec<Part>, grip: Grip, hand: Hand, up: f32, jolt: f32) -> R {
    let turn = facing(hand, up, jolt);
    mount_turned(out, grip, turn);
    turn
}

pub(crate) fn facing(hand: Hand, up: f32, jolt: f32) -> R {
    let side = if hand == Hand::Left { -1. } else { 1. };
    let idle = 1. - up;
    yaw(side * (idle * 0.9 + jolt * 0.16))
        .then(pitch(-0.45 * idle - 0.24 * jolt))
        .then(roll(-side * jolt * 0.14))
}

pub(crate) fn mount_turned(out: &mut Vec<Part>, grip: Grip, turn: R) {
    let bar = V(-GRIP_DEPTH / NEAR, 0., MIDDLE);
    gem_matter::pose(Figure::Shield, Act::Idle, 0., out);
    for part in out {
        part.at = grip.at + turn.go(part.at - bar);
        part.turn = turn.then(part.turn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::Ev;
    use gem_matter::R;

    #[test]
    fn shield_impulse_stays_on_the_receiving_seat_and_hand() {
        let block = |cells| Event { kind: Ev::Blocked, cells, ..Default::default() };
        let mut hands = [0.; 2];
        impacts(&mut hands, 2, &[block(1), block(2 << 2 | 2)], 0.02);
        assert_eq!(hands, [0., 1.]);
        impacts(&mut hands, 2, &[], 0.1);
        assert_eq!(hands, [0., 0.5]);
    }

    #[test]
    fn shield_bar_stays_in_the_grip_through_the_raise_and_deflection() {
        let grip = Grip { at: V(0.43, -0.24, 1.12), turn: R::ID };
        let mut parts = Vec::new();
        for hand in Hand::ALL {
            for (up, jolt) in [(0., 0.), (0.6, 0.), (1., 0.), (1., 1.)] {
                mount(&mut parts, grip, hand, up, jolt);
                let board = parts[0];
                assert!((board.at - board.turn.2 * (GRIP_DEPTH / NEAR) - grip.at).len() < 0.0001);
            }
        }
    }
}
