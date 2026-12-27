//! Select the authored crossbow motion from this seat's current weapon state.

use gem_core::Player;
use gem_matter::{Act, Figure, span};

pub(crate) fn phase(p: &Player, in_hand: bool, since_shot: f32) -> (Act, f32) {
    let recoil = span(Figure::ArmCrossbow, Act::Attack).0;
    if in_hand && p.arms.load > 0. { (Act::Open, p.crossbow_load_progress()) }
    else if in_hand && p.crossbow_loaded() { (Act::Carry, 0.) }
    else if (0. ..recoil).contains(&since_shot) { (Act::Attack, since_shot / recoil) }
    else { (Act::Idle, 0.) }
}
