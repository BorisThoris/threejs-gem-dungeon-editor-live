//! Ether spent on each stroke, the time a bite takes, and the reach of a cut.
pub const BITE: f32 = 50.;
pub const CHEW: u8 = 48;
pub const CRUNCH: f32 = 5.;
pub const STOKE: f32 = 10.;
pub const THRUST: f32 = 10.;
pub const LOOSE: f32 = 12.;
pub const FIT: f32 = 4.;
pub const WIDE: f32 = 8.;
pub const WIDENS: f32 = 1.6;
pub const NEAR: f32 = 0.75;
pub const PATH: f32 = 0.45;
pub const UPROOT: f32 = 1.6;
pub const EMBER: f32 = 1.;
pub const SWEEP: f32 = 1.7;
pub const TOSS: f32 = 4.;
pub const LIFT: f32 = 1.2;
pub const JOINT: f32 = 0.6;
pub const HIT: i32 = 3;
pub const MANY: usize = 6;
pub const PRESS: f32 = 0.55;
pub const BITE_EPS: f32 = 0.01;
pub const MIN_GRIP: f32 = 0.65;
pub const FIT_GRAINS: u16 = 40;
pub const COALS: u8 = 3;
pub const CROOK: f32 = 1.4;
pub const SIGHT: f32 = 1.25;
pub const BELL: f32 = 0.9;
pub const BRACE: f32 = 1.25;
pub const WORN: f32 = 0.75;
/// A single inlay, paid when cut. Working it costs the usual impact price each time.
pub const INLAY_GRAINS: u16 = 40;
pub const INLAY_ETHER: f32 = 20.;
/// How much more a working costs, of its price, where nothing between the hand and the edge leads. Less of the way is less of it.
pub const STRAINS: f32 = 0.5;
/// Steps a staff gathers before its first stroke lets go, a sixtieth of a second each.
pub const GATHERS: u8 = 12;
/// And from there until the second follows.
pub const FOLLOWS: u8 = 12;
