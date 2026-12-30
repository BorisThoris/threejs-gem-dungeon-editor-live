//! What pushed somebody in this step, whoever or whatever did it: a blow, a boot, a blast, a stone that fell on them. There is one way to say it,
//! in momentum at a place, and whoever draws a body asks for that and never for what kind of thing it was. No rule reads it, and it is in no save.

use gem_matter::struck::{KILOS, METRES};
use gem_matter::{Stuff, V};
use crate::state::World;
use crate::tuning::felt::KEEPS;

/// Places are in tiles with z absolute, weights in grains of stone as `Stuff::weighs` has them, and momentum is those times tiles a second.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Felt {
    /// The creature it met, by its id, and where.
    pub who: u32, pub at: V,
    /// The momentum it comes with, and for how many seconds it presses. 0 for a knock.
    pub push: V, pub over: f32,
    /// What weighs behind it, so that a light thing gives a heavy body less than it has. 0 for a pressure, which gives all of it.
    pub behind: f32,
    /// What it met there, and what it is of.
    pub on: Stuff, pub by: Stuff,
}
impl Felt {
    /// So many kilograms at so many metres a second along `way`, as arms and boots are told of.
    pub(crate) fn thrown(who: u32, at: V, way: V, (kilos, fast, over): (f32, f32, f32), on: Stuff, by: Stuff) -> Felt {
        let behind = kilos / KILOS;
        Felt { who, at, push: way.norm() * (behind * fast / METRES), over, behind, on, by }
    }
    /// The same in newton seconds, and the kilograms behind it.
    pub fn newton_seconds(&self) -> f32 { self.push.len() * KILOS * METRES }
    pub fn kilos(&self) -> f32 { self.behind * KILOS }
}

impl World {
    /// Everybody who was pushed in the last step.
    pub fn felt(&self) -> &[Felt] { &self.sim.felt_by }
    pub(crate) fn feels(&mut self, f: Felt) { if self.sim.felt_by.len() < KEEPS { self.sim.felt_by.push(f); } }
}
