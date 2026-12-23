//! Slag that sets where it is wetted, is stiff and brittle there, and runs again in a fire.

use crate::ether::Cut;
use crate::state::*;

impl World {
    pub(super) fn cinder_step(&mut self, _m: &mut Mob, _cold: bool) {}
    pub(super) fn cinder_struck(&mut self, _m: &mut Mob, _damage: i32, _cut: &Cut) -> bool { false }
}
