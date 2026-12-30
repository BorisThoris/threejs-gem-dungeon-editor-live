//! Where a place on the first-person arm lies, whichever mesh draws it.

use gem_matter::{R, V};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    /// 0 at the fingertips, 1 at the wrist, 2 at the elbow, 3 at the shoulder.
    pub along: f32,
    /// Round the limb in turns, 0 to 1, with 0 on the back of the hand.
    pub round: f32,
}

/// The limb cut across, as it is posed. What is worn on the arm is built round a row of these, from the wrist up.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ring {
    pub at: V,
    /// The first axis points out of the back of the hand, the third up the arm to the shoulder.
    pub turn: R,
    /// Half as wide as the limb is there, along the first axis and the second.
    pub half: (f32, f32),
    /// As in `Spot`.
    pub along: f32,
}
