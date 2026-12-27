//! Present a catch before yielding into the recovery.

use crate::{camera::Camera, grains::Grains};
use gem_core::{Weapon, make::Make};
use gem_matter::{Act, Figure, Part, V};

pub(crate) const RECOVER: f32 = 0.23;

pub(crate) fn catch(age: f32) -> (f32, f32) {
    let cross = 1. - super::smooth((age - 0.060) / 0.160);
    let yield_back = super::smooth(age / 0.035) * (1. - super::smooth((age - 0.035) / 0.105));
    (cross, yield_back)
}

/// Place the catch cue on the visible blade or haft, using the same fitted grip as the arm.
pub(super) fn contact(f: Figure, w: Weapon, u: f32, shift: V, cam: &Camera, left: bool, side: f32, made: Option<Make>) -> Option<V> {
    let reach = match w {
        Weapon::Found => return None,
        Weapon::Knife => 0.30,
        Weapon::Greatsword => 0.54,
        Weapon::Maul | Weapon::Bill | Weapon::Staff | Weapon::Spear => 0.52,
        Weapon::Flail | Weapon::Pick | Weapon::Axe => 0.41,
        _ => 0.48,
    };
    let (at, turn) = gem_matter::hands::grip(f, Act::Carry, u);
    let along = (reach - side * if left { -0.07 } else { 0.07 }) * gem_core::make::proportions(w, made).0;
    let point = Part { at: at + turn.2 * along, turn };
    Some(Grains::held_part(f, point, shift, cam, left).at)
}
