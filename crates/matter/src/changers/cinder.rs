//! A man's height of slag, with a crust on it. (Stand-in shapes: see NOTES of foes4.)

use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Stuff, Zone};

const SKIN: Mat = mat(FIRE).glow(0.9).of(Stuff::Slag);
pub fn build(m: &mut Model, act: Act, t: f32) {
    let up = if act == Act::Attack { (t * std::f32::consts::PI).sin() * 0.3 } else { 0. };
    for (z, y) in [(Zone::LegL, -0.14), (Zone::LegR, 0.14)] { m.on(z).put(SKIN, orb(0.12), v(0., y, 0.18)); }
    m.on(Zone::Torso).put(SKIN, orb(0.32), v(0., 0., 0.6)).on(Zone::Head).put(SKIN, orb(0.16), v(0.05, 0., 1.05));
    for (z, y) in [(Zone::ArmL, -0.36), (Zone::ArmR, 0.36)] { m.on(z).put(SKIN, orb(0.14), v(0.15 + up, y, 0.6)); }
}
