//! Who was here before anybody dug: a pale hunter without eyes, and a slow thing in a shell that lives on the walls.

use crate::Act;
use crate::sdf::Model;

pub fn olm(m: &mut Model, act: Act, t: f32) { crate::vermin::stoat(m, act, t) }
pub fn chiton(m: &mut Model, act: Act, t: f32) { crate::vermin::louse(m, act, t) }
