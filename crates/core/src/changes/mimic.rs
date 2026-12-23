//! What passes for a crate.

use crate::state::*;

impl World {
    pub(super) fn mimic_acts(&mut self, _m: &mut Mob, _d: f32, _dir: f32, _speed: f32) -> Option<bool> { None }
    pub(super) fn mimic_hears(&mut self, _m: &mut Mob, _n: &crate::sim::Noise, _d: f32) -> bool { false }
}
