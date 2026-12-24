//! What stands on roots: it feels and holds whoever is in what grows out from it.

use crate::state::*;

impl World {
    pub(super) fn briar_step(&mut self, _m: &mut Mob) {}
    pub(super) fn briar_acts(&mut self, _m: &mut Mob, _d: f32, _dir: f32) -> Option<bool> { None }
}
