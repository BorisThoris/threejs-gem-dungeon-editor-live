//! Which place of the world a floor is, whatever its number on the stair says. The land, each floor, the Crown's chamber: every
//! one has a name of its own for as long as a run lasts, and nobody who wants to know whether it is still the same one asks how
//! deep it lies. What a place was built as is `place`'s business.

use crate::map::Floor;
use crate::tuning::FLOORS;

/// The name of a place. Every cycle goes on counting where the last one ended, so that none is used twice in a run.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct PlaceId(pub u16);
impl PlaceId {
    /// The land is 0, and stays that through all cycles: it is the same land.
    pub fn of(depth: u32, cycle: u32) -> PlaceId { PlaceId(if depth == 0 { 0 } else { (depth + cycle * (FLOORS + 1)) as u16 }) }
}

/// What whoever has drawn a place, or listened to it, keeps to know that it is still the one: the run's seed for it, its name, and how
/// often it has been made anew under that name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Which { pub seed: u32, pub place: PlaceId, pub anew: u32 }

impl Floor {
    pub fn which(&self) -> Which { Which { seed: self.seed, place: self.place, anew: self.anew } }
    /// Something about it is otherwise that never is in a run, such as a wall where none was. Whoever has drawn it draws all of it again.
    pub fn made_anew(&mut self) { self.anew += 1; }
    /// It comes after another that somebody has drawn, and is not that one, however alike they are.
    pub fn comes_after(&mut self, was: &Floor) { if self.which() == was.which() { self.anew = was.anew + 1; } }
}
