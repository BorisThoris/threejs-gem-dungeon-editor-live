//! What the world has left on the first-person arm: blood, soot and rime, from the grains of the same limb.

use super::spot::Spot;
use gem_core::ether::Body;

pub(super) struct Marks;

impl Marks {
    /// `limb`: one arm of the player as `gem_core::seen::limb_of` has it.
    pub(super) fn of(_limb: &Body) -> Marks { Marks }

    /// The color and gloss of a vertex with what lies on it there.
    pub(super) fn stain(&self, _at: Spot, finish: [f32; 4]) -> [f32; 4] { finish }
}
