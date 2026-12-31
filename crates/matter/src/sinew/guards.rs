//! How weapons are held when nobody is struck with them, after the fencing books, and what the body does through a blow.
//!
//! The books give words and pictures. All places and turns are estimates fitted to them: centimetres from the right shoulder as it stands
//! once the trunk has turned, ahead, to the right and up. The eye looks ahead whatever the trunk does.

use super::measure::*;
use super::plan::Beats;
use crate::sdf::*;

/// `trunk`: so many degrees the right shoulder is back. `slide`: how far up the haft from the middle of its grip the right hand is, in
/// metres, and `other` the left one, where it takes two.
pub struct Guard { pub trunk: f32, pub hand: V, pub along: V, pub edge: V, pub slide: f32, pub other: f32 }

/// Meyer's straight parry: the arm out, the long edge to the other, the point up. A sword rests in it, and turned by a third of a right angle,
/// as a hand lies about a grip that is not clenched. So one sees the breadth of the blade as well.
pub const STRAIGHT_PARRY: Guard = Guard { trunk: -20., hand: V(50., 0., 2.), along: V(0.60, -0.08, 0.79), edge: V(0.67, -0.48, -0.56), slide: 0., other: 0. };
/// Meyer's iron gate: the hilt low before the knee, the point to the face.
pub const IRON_GATE: Guard = Guard { trunk: -15., hand: V(38., -10., -32.), along: V(0.85, -0.18, 0.50), edge: V(0.51, 0., -0.86), slide: 0., other: 0. };
/// The ox: the hilt before the brow, the point hanging toward the face.
pub const OX: Guard = Guard { trunk: -15., hand: V(44., 10., 18.), along: V(0.89, -0.35, -0.30), edge: V(0.30, 0.10, 0.95), slide: 0., other: 0. };
/// The strong of the blade is put out across what comes: the straight parry carried on to the left. Ours, not a book's.
pub const PUT_ACROSS: Guard = Guard { trunk: -25., hand: V(48., -10., 5.), along: V(0.25, -0.85, 0.46), edge: V(0.86, 0.42, 0.31), slide: 0., other: 0. };
/// Meyer's upper guard with a staff, brought down for a short haft: the butt before the belly, the head up. The left hand is far below
/// what an eye sees that looks ahead.
pub const UPPER_GUARD: Guard = Guard { trunk: 12., hand: V(50., 0., 5.), along: V(0.45, 0.15, 0.88), edge: V(0.89, 0., -0.45), slide: 0.10, other: -0.27 };
/// Between that and the cross of *Le Jeu de la Hache*: the hands a forearm apart, the haft aslant before the breast with its head up to
/// the right. A maul rests in it, since both hands are seen.
pub const ASLANT: Guard = Guard { trunk: -8., hand: V(54., -4., 13.), along: V(0.28, 0.75, 0.29), edge: V(0.72, 0., -0.69), slide: 0.18, other: -0.12 };
/// The cross itself: the haft held out level between both hands, before what comes from above.
pub const CROSS: Guard = Guard { trunk: -10., hand: V(52., -2., 19.), along: V(0.15, 0.98, -0.08), edge: V(0.98, -0.15, 0.10), slide: 0.20, other: -0.20 };
/// What a maul's way home from below bends towards, first and then: the haft drawn in along the body, and its head brought up before it.
/// Nobody ever stands so, and the weapon only comes near them. Found by trying, for the least haste with every joint in its bounds.
pub const DRAWN_IN: Guard = Guard { trunk: 0., hand: V(42., -5.5, -17.5), along: V(0.66, 0.13, -0.36), edge: V(1., 0., -0.78), slide: -0.08, other: -0.17 };
pub const BROUGHT_UP: Guard = Guard { trunk: -13., hand: V(32., -14., -33.), along: V(0.77, 0.20, 0.61), edge: V(1., 0., 0.), slide: 0.15, other: -0.24 };

/// Something held: where the middle of its grip is, and how it is turned, with its length along z and its edge along x.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Haft { pub at: V, pub turn: R }
/// What the body is to do, besides the blow: a guard, how far round the trunk is and how far up the haft both hands are.
#[derive(Clone, Copy, Debug)]
pub struct Stance { pub haft: Haft, pub trunk: f32, pub slide: f32, pub other: f32 }

impl Guard {
    /// As it is seen from the eye, in metres.
    pub fn stance(&self) -> Stance {
        let trunk = degrees(self.trunk);
        let hand = V(SPINE.0, 0., SPINE.1) + yaw(trunk).go(V(0., ASIDE, 0.)) + self.hand * 0.01;
        let turn = aim(self.along, self.edge);
        Stance { haft: Haft { at: hand - turn.2 * self.slide, turn }, trunk, slide: self.slide, other: self.other }
    }
}
impl Stance {
    pub fn toward(&self, o: &Stance, k: f32) -> Stance {
        Stance { haft: Haft { at: self.haft.at.lerp(o.haft.at, k), turn: self.haft.turn.blend(o.haft.turn, k) }, trunk: lerp(self.trunk, o.trunk, k), slide: lerp(self.slide, o.slide, k), other: lerp(self.other, o.other, k) }
    }
}

/// How the body goes through a blow, at the moments the edge is drawn back, lands and is through: how far round the trunk would like to
/// be in degrees, how far the hand from the shoulder, and how far up the haft both hands are, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Blow { pub trunk: [f32; 3], pub reach: [f32; 3], pub slide: [f32; 3], pub other: [f32; 3] }
/// The same at one moment, with the trunk in radians.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Body { pub trunk: f32, pub reach: f32, pub slide: f32, pub other: f32 }
pub const CUT: Blow = Blow { trunk: [5., -20., -30.], reach: [0.44, 0.54, 0.50], slide: [0.; 3], other: [0.; 3] };
/// The point goes first, then the arm.
pub const THRUST: Blow = Blow { trunk: [5., -20., -25.], reach: [0.36, 0.57, 0.52], slide: [0.; 3], other: [0.; 3] };
/// With both hands on a long haft, down from above: the upper hand has come down to the lower, and the left shoulder leads, since the
/// left hand has to come across to the butt.
pub const HEAVE: Blow = Blow { trunk: [20., 35., 30.], reach: [0.42, 0.53, 0.50], slide: [0.02, -0.10, -0.10], other: [-0.24, -0.27, -0.27] };
/// The same drawn back up to the other side.
pub const BACK_UP: Blow = Blow { trunk: [20., 30., -15.], reach: [0.42, 0.53, 0.50], slide: [-0.06; 3], other: [-0.24; 3] };
/// Level round before one, with the whole trunk.
pub const SWEEP: Blow = Blow { trunk: [35., 15., -15.], reach: [0.42, 0.53, 0.50], slide: [-0.04; 3], other: [-0.24; 3] };
impl Blow {
    /// The same with the left hand leading: the other side of the trunk goes with it.
    pub const fn lefthanded(&self) -> Blow { let [a, b, c] = self.trunk; Blow { trunk: [-a, -b, -c], ..*self } }
    /// At that moment of it.
    pub fn at(&self, u: f32, beats: &Beats) -> Body {
        let of = |[a, b, c]: [f32; 3]| if u < beats.lands { lerp(a, b, smooth(beats.from, beats.lands, u)) } else { lerp(b, c, smooth(beats.lands, beats.through, u)) };
        Body { trunk: degrees(of(self.trunk)), reach: of(self.reach), slide: of(self.slide), other: of(self.other) }
    }
}

/// The line that a weapon covers in the rules: which way from the eye the foot of its edge lies, and which way its end. Any length will do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sight { pub foot: V, pub end: V }
