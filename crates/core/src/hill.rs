//! What kind of hill a run goes down into. It is drawn once, before anything is built, and everybody asks the same: how far the water and
//! the heat in the ground reach, how many seams and caves there are, and what the rooms were built like. So its floors have something in
//! common, and what lies before the gate says so to whoever looks before going in.
//!
//! Where the water comes from and where the heat is, `nature` says as it always did. Here is only how much of it there is.

use crate::map::{Biome, FLOORS_OF};
use crate::rng::Rng;
use crate::tuning::{FLOORS, hill::*};
use gem_matter::Stuff;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hill { /// Some of everything, as most are.
    Plain, /// Water stands in it.
    Wet, /// There is fire under it.
    Hot, /// Somebody dug here for what was in the rock.
    Rich, /// More of it is cave than house.
    Hollow, /// Ether comes up in more places than one.
    Steeped }

/// How much there is of what `nature` and the builders ask for: how far the pond, the stream and the heat reach beside what is usual, and
/// how many lodes, wells and caves there are more than usual.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lean { pub pond: f32, pub run: f32, pub hearth: f32, pub lodes: usize, pub wells: usize, pub caves: usize, /// How many of its floors were never anybody's house.
    pub dug: f32 }

impl Hill {
    pub const ALL: [Hill; 6] = [Hill::Plain, Hill::Wet, Hill::Hot, Hill::Rich, Hill::Hollow, Hill::Steeped];
    pub fn of(seed: u32) -> Hill {
        let mut rng = Rng::named(seed, "hill");
        if rng.chance(PLAIN) { Hill::Plain } else { *rng.pick(&Hill::ALL[1..]) }
    }
    pub fn lean(self) -> Lean { LEAN[self as usize] }
    /// One vein is washed out in water-bearing rock. A rich hill carries extra veins through the beds.
    pub fn lodes(self, usual: usize) -> usize { usual + self.lean().lodes - usize::from(self == Hill::Wet && usual > 1) }
    /// What a floor's rooms are built like, the way in to the first floor first. Every floor has something that the ones beside it have not:
    /// a stair is like both of its ends (`delve::mingle`).
    pub fn palette(self, depth: u32) -> [Biome; 3] {
        use Biome::*;
        let of = match self {
            Hill::Plain => FLOORS_OF,
            Hill::Wet => [[Stone, Moss, Cistern], [Cistern, Moss, Bone], [Bone, Cistern, Ember]],
            Hill::Hot => [[Timber, Stone, Ember], [Ember, Stone, Cistern], [Ember, Bone, Stone]],
            Hill::Rich => [[Timber, Stone, Ember], [Stone, Ember, Moss], [Ember, Bone, Stone]],
            Hill::Hollow => [[Stone, Moss, Timber], [Moss, Cistern, Bone], [Bone, Stone, Ember]],
            Hill::Steeped => [[Timber, Bone, Moss], [Bone, Moss, Cistern], [Ember, Bone, Stone]],
        };
        of[depth.clamp(1, FLOORS) as usize - 1]
    }
    /// What came out of it, and lies in a heap or a puddle before the gate.
    pub fn shows(self) -> Option<Stuff> {
        match self { Hill::Plain => None, Hill::Wet => Some(Stuff::Water), Hill::Hot => Some(Stuff::Clinker), Hill::Rich => Some(Stuff::Gravel), Hill::Hollow => Some(Stuff::Earth), Hill::Steeped => Some(Stuff::Quicksilver) }
    }
}
