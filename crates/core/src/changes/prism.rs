//! Crystal that grows plates out of loose ether, and cracks at a loud noise.

use crate::ether::Cut;
use crate::state::*;

impl World {
    pub(super) fn prism_step(&mut self, _m: &mut Mob) {}
    pub(super) fn prism_hears(&mut self, _m: &mut Mob, _n: &crate::sim::Noise, _d: f32) -> bool { false }
    pub(super) fn prism_struck(&mut self, _m: &mut Mob, _damage: i32, _cut: &Cut) -> bool { false }
}
