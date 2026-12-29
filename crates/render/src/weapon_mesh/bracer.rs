//! The plate worn on the first-person forearm, with the pieces missing that its wearer has lost.

use super::{Vertex, spot::Ring};
use gem_core::gear::Gear;

pub(super) struct Bracer;

impl Bracer {
    /// None where nothing is worn on that arm. `side`: 0 left, 1 right.
    pub(super) fn of(_gear: &Gear, _side: usize) -> Option<Bracer> { None }

    /// Closed plates round the forearm, in the frame the rings are in.
    pub(super) fn draw(&self, _out: &mut Vec<Vertex>, _forearm: &[Ring]) {}
}
