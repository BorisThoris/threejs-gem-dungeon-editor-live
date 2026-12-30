//! Where a place on the first-person arm lies, whichever mesh draws it.

use gem_matter::{R, V};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    /// 0 before the knuckles, 1 at the wrist, 2 at the elbow, 3 at the shoulder. Each finger has a sheet of its own past the arm:
    /// 4 at the tip of the forefinger and 5 behind its knuckle, and so on to the thumb from 8 to 9.
    pub along: f32,
    /// Round the limb in turns, 0 to 1, with 0 on the back of the hand.
    pub round: f32,
}

/// How many sheets there are, from the hand to the thumb. The one after the shoulder is empty, so that what ends there is on no finger.
pub(super) const SHEETS: usize = 9;
const FIRST: usize = 4;

/// Names for places on the hand, for whoever puts a cut or a bruise there.
#[allow(dead_code)]
impl Spot {
    pub const BACK: Spot = Spot { along: 0.70, round: 0. };
    pub const PALM: Spot = Spot { along: 0.70, round: 0.5 };
    /// On a finger, counted from the forefinger with the thumb at last. `down`: 0 at its tip and 1 just behind the knuckle.
    /// `round`: 0 at the nail and 0.5 on the pad.
    pub fn digit(n: usize, down: f32, round: f32) -> Spot { Spot { along: (FIRST + n) as f32 + down.clamp(0., 0.9999), round } }
    pub fn knuckle(n: usize) -> Spot { Spot::digit(n, 0.91, 0.) }
    /// Which finger it is on, and how far down that.
    pub fn on_digit(self) -> Option<(usize, f32)> {
        let sheet = self.along.max(0.) as usize;
        (FIRST..SHEETS).contains(&sheet).then(|| (sheet - FIRST, self.along - sheet as f32))
    }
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
